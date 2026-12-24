//! 原本を見るためのブラウザ。画面の一部に、別のwebviewを重ねて表示する。
//! 多くの省庁のサイトはiframeでの表示を拒むため、webviewを使う。
//! このwebviewには何の権限も与えない(capabilitiesは "main" だけが対象)。

use crate::store::Result;
use serde::{Deserialize, Serialize};
use tauri::webview::{DownloadEvent, NewWindowResponse, PageLoadEvent, WebviewBuilder};
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Rect, Url, Webview, WebviewUrl};

const LABEL: &str = "original";
const MAIN: &str = "main";

#[derive(Clone, Copy, Deserialize)]
pub struct Bounds {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

#[derive(Clone, Serialize)]
struct Page {
    url: String,
    loading: bool,
}

impl From<Bounds> for Rect {
    fn from(b: Bounds) -> Self {
        Rect {
            position: LogicalPosition::new(b.x, b.y).into(),
            size: LogicalSize::new(b.width.max(1.0), b.height.max(1.0)).into(),
        }
    }
}

fn web(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
}

fn err(e: tauri::Error) -> String {
    format!("原本のページを表示できません: {e}")
}

fn current(app: &AppHandle) -> Result<Webview> {
    app.get_webview(LABEL).ok_or_else(|| "原本のページを開いていません".into())
}

pub fn open(app: &AppHandle, url: &str, bounds: Bounds) -> Result<()> {
    let url = Url::parse(url).ok().filter(web).ok_or(format!("開けないURLです: {url}"))?;
    if let Some(view) = app.get_webview(LABEL) {
        view.set_bounds(bounds.into()).map_err(err)?;
        view.navigate(url).map_err(err)?;
        return view.show().map_err(err);
    }
    let handle = app.clone();
    let builder = WebviewBuilder::new(LABEL, WebviewUrl::External(url))
        // ページの中のabout:やblob:は許し、optree自身の画面や手元のファイルへは移らせない
        .on_navigation(|url| web(url) || matches!(url.scheme(), "about" | "blob"))
        .on_new_window(move |url, _| {
            // 新しい窓は作らず、同じ場所で開く
            if web(&url) && let Some(view) = handle.get_webview(LABEL) {
                let _ = view.navigate(url);
            }
            NewWindowResponse::Deny
        })
        .on_page_load(|view, payload| {
            let page = Page { url: payload.url().to_string(), loading: payload.event() == PageLoadEvent::Started };
            let _ = view.app_handle().emit_to(MAIN, "browser-page", page);
        })
        .on_download(|view, event| {
            if let DownloadEvent::Requested { url, .. } = event {
                let _ = view.app_handle().emit_to(MAIN, "browser-download", url.to_string());
            }
            false
        });
    let window = app.get_window(MAIN).ok_or("画面がありません")?;
    let rect: Rect = bounds.into();
    window.add_child(builder, rect.position, rect.size).map_err(err)?;
    Ok(())
}

pub fn place(app: &AppHandle, bounds: Option<Bounds>) -> Result<()> {
    let Some(view) = app.get_webview(LABEL) else { return Ok(()) };
    match bounds {
        Some(bounds) => {
            view.set_bounds(bounds.into()).map_err(err)?;
            view.show().map_err(err)
        }
        None => view.hide().map_err(err),
    }
}

pub fn step(app: &AppHandle, action: &str) -> Result<()> {
    let view = current(app)?;
    match action {
        "back" => view.eval("history.back()"),
        "forward" => view.eval("history.forward()"),
        "reload" => view.reload(),
        _ => return Err(format!("知らない操作です: {action}")),
    }
    .map_err(err)
}

pub fn close(app: &AppHandle) -> Result<()> {
    app.get_webview(LABEL).map_or(Ok(()), |view| view.close().map_err(err))
}
