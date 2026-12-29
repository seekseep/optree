//! 原本を見るためのブラウザ。画面の一部に、別のwebviewを重ねて表示する。
//! 多くの省庁のサイトはiframeでの表示を拒むため、webviewを使う。
//! このwebviewには何の権限も与えない(capabilitiesは "main" だけが対象)。

use crate::marks::{CAPTURE_CSP, Capture, Highlight, Page, Passage, same_page};
use crate::store::{Result, Store};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::mpsc;
use std::time::Duration;
use tauri::webview::{DownloadEvent, NewWindowResponse, PageLoadEvent, WebviewBuilder};
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Rect, Url, Webview, WebviewUrl};

const LABEL: &str = "original";
const MAIN: &str = "main";
/// スナップショットを開くためのURLの種類。Windowsでは http://snapshot.localhost/ になる
pub const CAPTURE_SCHEME: &str = "snapshot";
/// 原本のページの中で動かす処理。ページからアプリを呼ぶ道は作らず、結果を受け取るだけにする
const PAGE_JS: &str = include_str!("page.js");
/// これより縮めると文字が読めない
const MIN_ZOOM: f64 = 0.6;

#[derive(Clone, Copy, Deserialize)]
pub struct Bounds {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    /// 画面の中身の高さ(window.innerHeight)
    viewport: f64,
}

#[derive(Clone, Serialize)]
struct Loaded {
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

/// Macでは画面の中身がタイトルバーの下から始まり、重ねるwebviewの位置は窓の上端から数えるので、その差を足す
fn on_window(app: &AppHandle, mut bounds: Bounds) -> Result<Rect> {
    let main = app.get_webview(MAIN).ok_or("画面がありません")?;
    let scale = main.window().scale_factor().map_err(err)?;
    let height = main.size().map_err(err)?.to_logical::<f64>(scale).height;
    bounds.y += (height - bounds.viewport).clamp(0.0, 100.0);
    Ok(bounds.into())
}

pub fn open(app: &AppHandle, url: &str, bounds: Bounds) -> Result<()> {
    let url = Url::parse(url).ok().filter(web).ok_or(format!("開けないURLです: {url}"))?;
    let rect = on_window(app, bounds)?;
    if let Some(view) = app.get_webview(LABEL) {
        view.set_bounds(rect).map_err(err)?;
        view.navigate(url).map_err(err)?;
        return view.show().map_err(err);
    }
    let handle = app.clone();
    let builder = WebviewBuilder::new(LABEL, WebviewUrl::External(url))
        // ページの中のabout:やblob:は許し、optree自身の画面や手元のファイルへは移らせない
        .on_navigation(|url| web(url) || matches!(url.scheme(), "about" | "blob" | CAPTURE_SCHEME))
        .on_new_window(move |url, _| {
            // 新しい窓は作らず、同じ場所で開く
            if web(&url) && let Some(view) = handle.get_webview(LABEL) {
                let _ = view.navigate(url);
            }
            NewWindowResponse::Deny
        })
        .on_page_load(|view, payload| {
            let page = Loaded { url: payload.url().to_string(), loading: payload.event() == PageLoadEvent::Started };
            let _ = view.app_handle().emit_to(MAIN, "browser-page", page);
        })
        .on_download(|view, event| {
            if let DownloadEvent::Requested { url, .. } = event {
                let _ = view.app_handle().emit_to(MAIN, "browser-download", url.to_string());
            }
            false
        });
    let window = app.get_window(MAIN).ok_or("画面がありません")?;
    window.add_child(builder, rect.position, rect.size).map_err(err)?;
    Ok(())
}

pub fn place(app: &AppHandle, bounds: Option<Bounds>) -> Result<()> {
    let Some(view) = app.get_webview(LABEL) else { return Ok(()) };
    match bounds {
        Some(bounds) => {
            view.set_bounds(on_window(app, bounds)?).map_err(err)?;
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

/// スナップショットを画面に渡す。写しの中のスクリプトや外への通信は止める
pub fn serve_capture(store: Result<Store>, path: &str) -> tauri::http::Response<Vec<u8>> {
    let page = store.and_then(|s| s.capture_html(&format!("snapshots{path}")));
    let (status, body) = match page {
        Ok(html) => (200, html),
        Err(e) => (404, e.into_bytes()),
    };
    tauri::http::Response::builder()
        .status(status)
        .header("Content-Type", if status == 200 { "text/html; charset=utf-8" } else { "text/plain; charset=utf-8" })
        .header("Content-Security-Policy", CAPTURE_CSP)
        .header("X-Content-Type-Options", "nosniff")
        .body(body)
        .unwrap()
}

pub fn open_capture(app: &AppHandle, store: &Store, path: &str) -> Result<()> {
    store.capture_html(path)?;
    let base = if cfg!(windows) { "http://snapshot.localhost" } else { "snapshot://localhost" };
    let url = format!("{base}{}", path.trim_start_matches("snapshots"));
    current(app)?.navigate(url.parse().map_err(|_| "スナップショットを開けません")?).map_err(err)
}

/// スナップショットを開いているときに、そのファイルの場所を返す
fn capture_path(url: &Url) -> Option<String> {
    let host = url.host_str().unwrap_or_default();
    (url.scheme() == CAPTURE_SCHEME || host == "snapshot.localhost").then(|| format!("snapshots{}", url.path()))
}

/// ページの中で処理を動かし、結果を受け取る。中身はページが自由に変えられるので、信用せずに使う
fn ask<T: DeserializeOwned>(view: &Webview, op: &str, arg: Value) -> Result<T> {
    let (tx, rx) = mpsc::channel();
    let js = format!(
        "(() => {{ try {{ return JSON.stringify({{ ok: ({PAGE_JS})({}, {arg}) }}) }} catch (e) {{ return JSON.stringify({{ error: String(e?.message ?? e) }}) }} }})()",
        json!(op)
    );
    view.eval_with_callback(js, move |result| {
        let _ = tx.send(result);
    })
    .map_err(err)?;
    let raw = rx.recv_timeout(Duration::from_secs(20)).map_err(|_| "ページから返事がありません。読み込みが終わってから、もう一度行ってください")?;
    let refused = "このページは読み取れません(PDFはまだ対応していません)";
    let text: String = serde_json::from_str(&raw).map_err(|_| refused)?;
    let mut reply: Value = serde_json::from_str(&text).map_err(|_| refused)?;
    if let Some(e) = reply["error"].as_str() {
        return Err(e.chars().take(200).collect());
    }
    serde_json::from_value(reply["ok"].take()).map_err(|_| refused.into())
}

/// 横に長いページは、右端が切れないように縮める
pub fn fit(app: &AppHandle) -> Result<()> {
    let view = current(app)?;
    view.set_zoom(1.0).map_err(err)?;
    std::thread::sleep(Duration::from_millis(80));
    let ratio: f64 = ask(&view, "fit", Value::Null)?;
    if ratio < 0.99 { view.set_zoom(ratio.max(MIN_ZOOM)).map_err(err) } else { Ok(()) }
}

/// 今のページのスナップショットを残す。スナップショットを見ているときは、そのスナップショットを返す
pub fn capture(app: &AppHandle, store: &Store, item: &str) -> Result<Capture> {
    let view = current(app)?;
    let url = view.url().map_err(err)?;
    if let Some(path) = capture_path(&url) {
        let known = store.captures().into_iter().find(|c| c.path == path && c.item == item);
        return known.ok_or("スナップショットの一覧に無いファイルです".into());
    }
    let text: String = ask(&view, "text", Value::Null)?;
    if let Some(same) = store.same_capture(item, url.as_str(), &text) {
        return Ok(same);
    }
    let page: Page = ask(&view, "capture", Value::Null)?;
    store.save_capture(item, url.as_str(), &page)
}

/// ページで選ばれている文に印を付ける。スナップショットがまだ無いか、ページが変わっていれば、先にスナップショットを残す
pub fn highlight(app: &AppHandle, store: &Store, item: &str, kind: &str) -> Result<String> {
    let passage: Passage = ask(&current(app)?, "selection", Value::Null)?;
    let capture = capture(app, store, item)?;
    store.add_highlight(&capture, kind, &passage)
}

/// 開いているページに印を描き、見つからなかったものの番号を返す
pub fn paint(app: &AppHandle, store: &Store, item: &str) -> Result<Vec<String>> {
    let view = current(app)?;
    let url = view.url().map_err(err)?;
    let page = match capture_path(&url) {
        Some(path) => store.captures().into_iter().find(|c| c.path == path).ok_or("スナップショットの一覧に無いファイルです")?.url,
        None => url.to_string(),
    };
    let all: Vec<Highlight> = store.highlights(&mut vec![]).into_iter().filter(|h| h.item == item).collect();
    let here: Vec<Value> = all
        .iter()
        .filter(|h| same_page(&h.url, &page))
        .map(|h| json!({ "id": h.id, "kind": h.kind, "candidate": h.candidate, "quote": h.quote, "before": h.before, "after": h.after }))
        .collect();
    let painted: Vec<String> = ask(&view, "paint", json!(here))?;
    Ok(all.into_iter().map(|h| h.id).filter(|id| !painted.contains(id)).collect())
}

pub fn reveal(app: &AppHandle, id: &str) -> Result<()> {
    ask::<bool>(&current(app)?, "reveal", json!(id)).map(|_| ())
}
