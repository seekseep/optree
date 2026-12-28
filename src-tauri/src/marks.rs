//! 原本に付けるハイライトと、その根拠として残す魚拓(ページの写し)。
//! ハイライトは highlights/D001.md に1件1見出しで、魚拓は snapshots/D001/ に置き、一覧を snapshots/README.md に書く。

use crate::store::*;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

pub const MARKS: [&str; 2] = ["大事", "注意"];
const SELF: &str = "自分";
const CLAUDE: &str = "Claude";
const CANDIDATE: &str = "候補";
const KEPT: &str = "残す";
const LIST: &str = "snapshots/README.md";
const LIST_HEADER: &str = "# 魚拓の一覧\n\nハイライトを付けたときなどに残した、原本のページの写し。前の写しは消さず、変わっていれば新しく残す。\n\n| データ | 魚拓 | 残した日時 | 元のURL |\n|---|---|---|---|\n";
/// 写しの中では、スクリプトも外への通信も一切動かさない
pub const CAPTURE_CSP: &str =
    "default-src 'none'; img-src data:; style-src 'unsafe-inline'; form-action 'none'; base-uri 'none'";
const MAX_HTML: usize = 30 << 20;
const MAX_TEXT: usize = 8 << 20;
const MAX_QUOTE: usize = 1000;
const CONTEXT: usize = 30;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Highlight {
    pub item: String,
    pub id: String,
    /// 大事 か 注意
    pub kind: String,
    /// 自分 か Claude
    pub by: String,
    /// Claudeが付けたものは、利用者が残すと決めるまで候補
    pub candidate: bool,
    pub date: String,
    pub url: String,
    /// データフォルダからの相対パス
    pub capture: String,
    /// 同じ文が何度も出るページで、場所を決めるための前後の文字(空白は除く)
    pub before: String,
    pub after: String,
    pub quote: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Capture {
    pub item: String,
    pub path: String,
    pub date: String,
    pub url: String,
}

/// 原本のページで選ばれた文
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Passage {
    pub quote: String,
    #[serde(default)]
    pub before: String,
    #[serde(default)]
    pub after: String,
}

/// 原本のページから取り出した写し
#[derive(Debug, Clone, Deserialize)]
pub struct Page {
    pub html: String,
    pub text: String,
}

/// Claudeが候補として挙げる箇所
#[derive(Debug, Clone, Deserialize)]
pub struct Point {
    pub quote: String,
    pub note: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct HighlightPatch {
    pub kind: Option<String>,
    /// true で候補から外し、残すと決める
    pub keep: Option<bool>,
    pub note: Option<String>,
}

/// 改行や空白の入り方は画面と写しで変わるので、除いてから比べる
pub fn squash(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace() && *c != '\u{feff}').collect()
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// ページ内の位置(#以降)の違いは、同じページとして扱う
pub fn same_page(a: &str, b: &str) -> bool {
    let page = |u: &str| u.split('#').next().unwrap_or_default().replace('|', "%7C");
    page(a) == page(b)
}

fn parse(item: &str, text: &str) -> Vec<Highlight> {
    let mut found: Vec<Highlight> = Vec::new();
    for line in text.lines() {
        if let Some(id) = line.strip_prefix("## ") {
            found.push(Highlight {
                item: item.into(), id: id.trim().into(), kind: String::new(), by: String::new(), candidate: false,
                date: String::new(), url: String::new(), capture: String::new(), before: String::new(),
                after: String::new(), quote: String::new(), note: String::new(),
            });
            continue;
        }
        let Some(h) = found.last_mut() else { continue };
        if !h.quote.is_empty() {
            h.note.push_str(line);
            h.note.push('\n');
        } else if let Some(quote) = line.strip_prefix("> ") {
            h.quote = quote.trim().into();
        } else if let Some((key, value)) = line.strip_prefix("- ").and_then(|l| l.split_once(": ")) {
            let value = value.trim().to_string();
            match key {
                "種類" => h.kind = value,
                "付けた人" => h.by = value,
                "状態" => h.candidate = value == CANDIDATE,
                "日付" => h.date = value,
                "URL" => h.url = value,
                "魚拓" => h.capture = value,
                "前" => h.before = value,
                "後" => h.after = value,
                _ => {}
            }
        }
    }
    found.retain(|h| !h.quote.is_empty() && MARKS.contains(&h.kind.as_str()));
    for h in &mut found {
        h.note = h.note.trim().into();
    }
    found
}

fn render(item: &str, highlights: &[Highlight]) -> String {
    let mut text = format!("# {item} のハイライト\n");
    for h in highlights {
        let state = if h.candidate { CANDIDATE } else { KEPT };
        text.push_str(&format!(
            "\n## {}\n\n- 種類: {}\n- 付けた人: {}\n- 状態: {state}\n- 日付: {}\n- URL: {}\n- 魚拓: {}\n- 前: {}\n- 後: {}\n\n> {}\n",
            h.id, h.kind, h.by, h.date, h.url, h.capture, h.before, h.after, h.quote
        ));
        if !h.note.is_empty() {
            // メモの中の見出しが、次のハイライトと混ざらないようにする
            let note: Vec<_> = h.note.lines().map(|l| if l.starts_with("## ") { format!("#{l}") } else { l.into() }).collect();
            text.push_str(&format!("\n{}\n", note.join("\n")));
        }
    }
    text
}

/// 写しの本文から文を探し、前後の文字を添える
fn locate(text: &str, quote: &str) -> Option<Passage> {
    let (text, needle) = (squash(text), squash(quote));
    let at = text.find(&needle).filter(|_| !needle.is_empty())?;
    let before: Vec<char> = text[..at].chars().rev().take(CONTEXT).collect();
    Some(Passage {
        quote: quote.into(),
        before: before.into_iter().rev().collect(),
        after: text[at + needle.len()..].chars().take(CONTEXT).collect(),
    })
}

impl Store {
    pub(crate) fn highlights(&self, problems: &mut Vec<String>) -> Vec<Highlight> {
        let Ok(files) = fs::read_dir(self.root().join("highlights")) else { return vec![] };
        let mut found = Vec::new();
        for entry in files.filter_map(|e| e.ok()) {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(item) = name.strip_suffix(".md").filter(|id| is_id(id, 'D')) else { continue };
            match read(&entry.path()) {
                Ok(text) => found.extend(parse(item, &text)),
                Err(e) => problems.push(format!("highlights/{name}: {e}")),
            }
        }
        found.sort_by_key(|h| (h.item.clone(), h.id.trim_start_matches('H').parse().unwrap_or(u32::MAX)));
        found
    }

    pub fn captures(&self) -> Vec<Capture> {
        let Ok(text) = read(&self.root().join(LIST)) else { return vec![] };
        let rows = tables(&text).into_iter().flat_map(|t| t.rows);
        rows.filter(|r| r.len() >= 4 && is_id(&r[0], 'D'))
            .filter_map(|r| {
                let name = LINK.captures(&r[1])?[1].to_string();
                let path = format!("snapshots/{}/{name}", r[0]);
                self.capture_file(&path).ok()?;
                Some(Capture { item: r[0].clone(), path, date: r[2].clone(), url: r[3].clone() })
            })
            .collect()
    }

    /// snapshots/D001/名前.html の形だけを通す
    fn capture_file(&self, path: &str) -> Result<std::path::PathBuf> {
        let parts: Vec<&str> = path.split('/').collect();
        let valid = matches!(parts[..], ["snapshots", item, name] if is_id(item, 'D')
            && name.strip_suffix(".html").is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit() || c == '-')));
        let full = self.root().join(path);
        if !valid || full.is_symlink() || !full.is_file() {
            return Err(format!("魚拓がありません: {path}"));
        }
        Ok(full)
    }

    pub fn capture_html(&self, path: &str) -> Result<Vec<u8>> {
        let path = self.capture_file(path)?;
        fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))
    }

    fn capture_text(&self, path: &str) -> Result<String> {
        read(&self.capture_file(path)?.with_extension("txt"))
    }

    fn item_exists(&self, id: &str) -> Result<()> {
        if is_id(id, 'D') && self.root().join(format!("data/{id}.md")).is_file() {
            return Ok(());
        }
        Err(format!("データ {id} がありません"))
    }

    /// 同じページを同じ本文で残した写し
    pub fn same_capture(&self, item: &str, url: &str, text: &str) -> Option<Capture> {
        let last = self.captures().into_iter().rfind(|c| c.item == item && same_page(&c.url, url))?;
        (squash(&self.capture_text(&last.path).ok()?) == squash(text)).then_some(last)
    }

    /// 今のページの写しを残す。前の写しから本文が変わっていなければ、それを使う
    pub fn save_capture(&self, item: &str, url: &str, page: &Page) -> Result<Capture> {
        self.item_exists(item)?;
        web_url(url)?;
        if squash(&page.text).is_empty() {
            return Err("ページに読める文章がないので、魚拓を残せません".into());
        }
        if page.html.len() > MAX_HTML || page.text.len() > MAX_TEXT {
            return Err("ページが大きすぎるので、魚拓を残せません".into());
        }
        let _lock = self.lock()?;
        if let Some(same) = self.same_capture(item, url, &page.text) {
            return Ok(same);
        }
        let dir = self.root().join("snapshots").join(item);
        fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let base = today();
        let name = (1..)
            .map(|n| if n == 1 { base.clone() } else { format!("{base}-{n:02}") })
            .find(|n| !dir.join(format!("{n}.html")).exists())
            .unwrap();
        let date = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
        // 先頭に置いた決まりが効くので、写しをほかのブラウザで開いてもスクリプトは動かない
        let html = format!(
            "<!doctype html>\n<meta charset=\"utf-8\">\n<meta http-equiv=\"Content-Security-Policy\" content=\"{CAPTURE_CSP}\">\n{}",
            page.html
        );
        write(&dir.join(format!("{name}.txt")), &page.text)?;
        write(&dir.join(format!("{name}.html")), &html)?;
        let list = self.root().join(LIST);
        if !list.is_file() {
            write(&list, LIST_HEADER)?;
        }
        let url = url.replace('|', "%7C");
        self.append_row(LIST, |_| true, &format!("| {item} | [{name}.html]({item}/{name}.html) | {date} | {url} |"))?;
        Ok(Capture { item: item.into(), path: format!("snapshots/{item}/{name}.html"), date, url })
    }

    fn edit_highlights<T>(&self, item: &str, edit: impl FnOnce(&mut Vec<Highlight>) -> Result<T>) -> Result<T> {
        self.item_exists(item)?;
        let _lock = self.lock()?;
        let path = self.root().join(format!("highlights/{item}.md"));
        let old = if path.is_file() { read(&path)? } else { String::new() };
        let mut highlights = parse(item, &old);
        // 読めない見出しがあるファイルを書き直すと、その部分が消えてしまう
        if highlights.len() != old.lines().filter(|l| l.starts_with("## ")).count() {
            return Err(format!("highlights/{item}.md に読めない部分があります。直してからもう一度行ってください"));
        }
        let result = edit(&mut highlights)?;
        let dir = path.parent().unwrap_or(Path::new("."));
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        write(&path, &render(item, &highlights))?;
        Ok(result)
    }

    fn push_highlight(
        list: &mut Vec<Highlight>, capture: &Capture, kind: &str, by: &str, passage: &Passage, note: &str,
    ) -> String {
        let max = list.iter().filter_map(|h| h.id.strip_prefix('H')?.parse::<u32>().ok()).max().unwrap_or(0);
        let id = format!("H{}", max + 1);
        let context = |t: &str| squash(t).chars().take(CONTEXT).collect::<String>();
        list.push(Highlight {
            item: capture.item.clone(), id: id.clone(), kind: kind.into(), by: by.into(), candidate: by == CLAUDE,
            date: today(), url: capture.url.clone(), capture: capture.path.clone(), before: context(&passage.before),
            after: context(&passage.after), quote: one_line(&passage.quote), note: note.trim().replace("\r\n", "\n"),
        });
        id
    }

    /// 利用者が原本で選んだ文に印を付ける
    pub fn add_highlight(&self, capture: &Capture, kind: &str, passage: &Passage) -> Result<String> {
        one_of(kind, &MARKS, "ハイライトの種類")?;
        required(&passage.quote, "ハイライトする文")?;
        if passage.quote.chars().count() > MAX_QUOTE {
            return Err(format!("一度にハイライトできるのは{MAX_QUOTE}文字までです"));
        }
        self.edit_highlights(&capture.item, |list| {
            let same = |h: &&mut Highlight| {
                h.capture == capture.path && squash(&h.quote) == squash(&passage.quote) && h.before == squash(&passage.before)
            };
            if let Some(same) = list.iter_mut().find(same) {
                // 同じ文にもう一度付けたら、種類の付け替えとして扱う
                same.kind = kind.into();
                same.candidate = false;
                return Ok(same.id.clone());
            }
            Ok(Self::push_highlight(list, capture, kind, SELF, passage, ""))
        })
    }

    /// Claudeが挙げた箇所を候補として付ける。写しの本文に無い文は受け付けない
    pub fn propose_highlights(&self, item: &str, kind: &str, points: &[Point]) -> Result<Vec<String>> {
        one_of(kind, &MARKS, "ハイライトの種類")?;
        let capture = self.latest_capture(item)?;
        let text = self.capture_text(&capture.path)?;
        let mut found = Vec::new();
        for point in points {
            required(&point.note, "理由")?;
            if point.quote.chars().count() > MAX_QUOTE {
                return Err(format!("文は{MAX_QUOTE}文字までにしてください: {}", point.quote));
            }
            let passage = locate(&text, &point.quote)
                .ok_or(format!("魚拓に無い文です。read_original の文をそのまま写してください: {}", point.quote))?;
            found.push((passage, &point.note));
        }
        self.edit_highlights(item, |list| {
            let mut ids = Vec::new();
            for (passage, note) in found {
                if !list.iter().any(|h| squash(&h.quote) == squash(&passage.quote)) {
                    ids.push(Self::push_highlight(list, &capture, kind, CLAUDE, &passage, note));
                }
            }
            Ok(ids)
        })
    }

    fn latest_capture(&self, item: &str) -> Result<Capture> {
        self.item_exists(item)?;
        self.captures().into_iter().rfind(|c| c.item == item).ok_or(format!(
            "{item} の魚拓がまだありません。show で original を開き、利用者に「魚拓を残す」を押してもらってください"
        ))
    }

    /// 最新の写しの本文を、長ければ分けて返す
    pub fn read_original(&self, item: &str, offset: usize) -> Result<(Capture, String, Option<usize>)> {
        const PART: usize = 20_000;
        let capture = self.latest_capture(item)?;
        let text = self.capture_text(&capture.path)?;
        let part: String = text.chars().skip(offset).take(PART).collect();
        let next = offset + part.chars().count();
        let more = text.chars().nth(next).is_some();
        Ok((capture, part, more.then_some(next)))
    }

    pub fn update_highlight(&self, item: &str, id: &str, patch: &HighlightPatch) -> Result<()> {
        if let Some(kind) = &patch.kind {
            one_of(kind, &MARKS, "ハイライトの種類")?;
        }
        self.edit_highlights(item, |list| {
            let h = list.iter_mut().find(|h| h.id == id).ok_or(format!("ハイライト {id} がありません"))?;
            if let Some(kind) = &patch.kind {
                h.kind = kind.clone();
            }
            if let Some(keep) = patch.keep {
                h.candidate = !keep;
            }
            if let Some(note) = &patch.note {
                h.note = note.trim().replace("\r\n", "\n");
            }
            Ok(())
        })
    }

    pub fn remove_highlight(&self, item: &str, id: &str) -> Result<()> {
        self.edit_highlights(item, |list| {
            let before = list.len();
            list.retain(|h| h.id != id);
            if list.len() == before { Err(format!("ハイライト {id} がありません")) } else { Ok(()) }
        })
    }
}
