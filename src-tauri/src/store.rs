//! データフォルダ(mdと画像)を読み書きする中核。
//! 画面の操作もチャットからの操作(MCP)も、必ずここを通る。

use crate::marks::{Capture, Highlight};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::fs::{self, File, OpenOptions};
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;

pub type Result<T> = std::result::Result<T, String>;

pub const KINDS: [&str; 6] = ["事実", "数値", "主張", "感情", "歴史", "文化・宗教"];
pub const RELIABILITIES: [&str; 3] = ["A", "B", "C"];
const PRIORITIES: [&str; 3] = ["高", "中", "低"];
const IMAGE_EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "webp", "gif"];
const NOT_CAPTURED: &str = "未取得";

static REF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b[DS]\d{2,}\b").unwrap());
pub(crate) static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[([^\]]*)\]\(([^)]*)\)").unwrap());
static NOTE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)\*\*[^*]*\*\*|[((].*?[))]").unwrap());

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Item {
    pub id: String,
    pub topic: String,
    pub kind: String,
    pub reliability: String,
    pub source: String,
    pub date: String,
    pub url: String,
    pub retrieved: String,
    /// データフォルダからの相対パス。まだ無ければ None
    pub screenshot: Option<String>,
    /// 利用者が自分の目で原本を確かめた日
    pub checked: Option<String>,
    pub title: String,
    pub body: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Source {
    pub id: String,
    pub name: String,
    pub url: String,
    pub provides: String,
    pub reliability: String,
    pub status: String,
    pub category: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Holder {
    pub name: String,
    pub stance: String,
    pub reason: String,
    pub refs: Vec<String>,
}

/// 意見の木の枝。同じ立場の人や団体をまとめる。
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Branch {
    pub stance: String,
    /// false は、発表でまだ確かめていない仮の枠組み
    pub confirmed: bool,
    pub holders: Vec<Holder>,
    pub refs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Topic {
    pub id: String,
    pub dir: String,
    pub title: String,
    pub priority: String,
    pub next: String,
    pub reason: String,
    pub status: String,
    pub files: Vec<String>,
    pub branches: Vec<Branch>,
}

/// 利用者自身の意見。直すときも前の版は消さず、日付ごとに積み重ねる
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Opinion {
    pub topic: String,
    pub file: String,
    pub date: String,
    pub next_review: String,
    pub refs: Vec<String>,
    pub view: String,
    pub reason: String,
    pub doubt: String,
    pub change: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub root: String,
    pub topics: Vec<Topic>,
    pub items: Vec<Item>,
    pub sources: Vec<Source>,
    pub opinions: Vec<Opinion>,
    pub highlights: Vec<Highlight>,
    pub captures: Vec<Capture>,
    /// 読めなかったファイル。黙って隠さず画面に出す
    pub problems: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewItem {
    pub topic: String,
    pub kind: String,
    pub reliability: String,
    pub source: String,
    pub title: String,
    pub body: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ItemPatch {
    pub kind: Option<String>,
    pub reliability: Option<String>,
    /// true で今日の日付を記録し、false で取り消す
    pub checked: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewSource {
    pub name: String,
    pub url: String,
    pub provides: String,
    pub reliability: String,
    pub category: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewTopic {
    pub title: String,
    /// フォルダ名に添える英字。空なら番号だけのフォルダにする
    #[serde(default)]
    pub slug: String,
    pub priority: String,
    #[serde(default)]
    pub next: String,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewPosition {
    pub topic: String,
    pub holder: String,
    pub stance: String,
    #[serde(default)]
    pub reason: String,
    pub refs: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewOpinion {
    pub topic: String,
    pub view: String,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub doubt: String,
    #[serde(default)]
    pub change: String,
    #[serde(default)]
    pub refs: Vec<String>,
    #[serde(default)]
    pub next_review: String,
}

#[derive(Debug, Clone)]
pub struct Store {
    root: PathBuf,
}

pub fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

fn io<T>(result: std::io::Result<T>, path: &Path) -> Result<T> {
    result.map_err(|e| format!("{}: {e}", path.display()))
}

pub(crate) fn read(path: &Path) -> Result<String> {
    // Windowsのgitなどで改行がCRLFになっていても同じに扱う
    Ok(io(fs::read_to_string(path), path)?.replace("\r\n", "\n"))
}

/// 途中で落ちても元のファイルが壊れないよう、別名で書いてから置き換える
pub(crate) fn write(path: &Path, text: &str) -> Result<()> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let temp = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    io(fs::write(&temp, text), &temp)?;
    let result = io(fs::rename(&temp, path), path);
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

fn split_row(line: &str) -> Option<Vec<String>> {
    let inner = line.trim().strip_prefix('|')?;
    let mut cells = vec![String::new()];
    let mut escaped = false;
    for c in inner.chars() {
        match c {
            '|' if !escaped => cells.push(String::new()),
            '|' => {
                cells.last_mut().unwrap().pop();
                cells.last_mut().unwrap().push('|');
            }
            _ => cells.last_mut().unwrap().push(c),
        }
        escaped = c == '\\';
    }
    if cells.last().is_some_and(|c| c.trim().is_empty()) {
        cells.pop();
    }
    Some(cells.into_iter().map(|c| c.trim().to_string()).collect())
}

fn is_rule(cells: &[String]) -> bool {
    !cells.is_empty() && cells.iter().all(|c| !c.is_empty() && c.chars().all(|c| "-: ".contains(c)))
}

fn cell(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").replace('|', "\\|")
}

pub(crate) struct Table {
    heading: String,
    header: Vec<String>,
    pub(crate) rows: Vec<Vec<String>>,
    /// 最後の行の次の行番号。ここに行を足す
    end: usize,
}

pub(crate) fn tables(text: &str) -> Vec<Table> {
    let lines: Vec<&str> = text.lines().collect();
    let mut found = Vec::new();
    let mut heading = String::new();
    let mut i = 0;
    while i < lines.len() {
        if let Some(h) = lines[i].strip_prefix("## ") {
            heading = h.trim().to_string();
        }
        let header = split_row(lines[i]);
        let rule = lines.get(i + 1).and_then(|l| split_row(l));
        if let (Some(header), Some(rule)) = (header, rule)
            && is_rule(&rule)
        {
            let mut end = i + 2;
            let mut rows = Vec::new();
            while let Some(row) = lines.get(end).and_then(|l| split_row(l)) {
                rows.push(row);
                end += 1;
            }
            found.push(Table { heading: heading.clone(), header, rows, end });
            i = end;
        } else {
            i += 1;
        }
    }
    found
}

fn insert_line(text: &str, at: usize, line: &str) -> String {
    let mut lines: Vec<&str> = text.lines().collect();
    lines.insert(at.min(lines.len()), line);
    lines.join("\n") + "\n"
}

fn refs(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for m in REF.find_iter(text) {
        if !out.iter().any(|r| r == m.as_str()) {
            out.push(m.as_str().to_string());
        }
    }
    out
}

fn plain(text: &str) -> String {
    LINK.replace_all(text, "$1").trim().to_string()
}

fn quote(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

fn unquote(text: &str) -> String {
    let text = text.trim();
    match text.strip_prefix('"').and_then(|t| t.strip_suffix('"')) {
        Some(inner) => inner.replace("\\\"", "\"").replace("\\\\", "\\"),
        None => text.to_string(),
    }
}

fn front_matter(text: &str) -> Option<(Vec<(String, String)>, &str)> {
    let rest = text.strip_prefix("---\n")?;
    let end = rest.find("\n---\n")?;
    let fields = rest[..end]
        .lines()
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_string(), unquote(v)))
        .collect();
    Some((fields, &rest[end + 5..]))
}

/// 前書きの1項目だけを書き換え、ほかの行は一切変えない
fn set_field(text: &str, key: &str, value: Option<&str>) -> Result<String> {
    let rest = text.strip_prefix("---\n").ok_or("前書きがありません")?;
    let end = rest.find("\n---\n").ok_or("前書きが閉じていません")?;
    let mut lines: Vec<String> = rest[..end].lines().map(String::from).collect();
    let at = lines.iter().position(|l| l.split_once(':').is_some_and(|(k, _)| k.trim() == key));
    match (at, value) {
        (Some(i), Some(v)) => lines[i] = format!("{key}: {v}"),
        (Some(i), None) => {
            lines.remove(i);
        }
        (None, Some(v)) => lines.push(format!("{key}: {v}")),
        (None, None) => {}
    }
    Ok(format!("---\n{}{}", lines.join("\n"), &rest[end..]))
}

pub(crate) fn one_of(value: &str, allowed: &[&str], label: &str) -> Result<()> {
    if allowed.contains(&value) {
        return Ok(());
    }
    Err(format!("{label}は {} のどれかにしてください(「{value}」)", allowed.join("、")))
}

pub(crate) fn required(value: &str, label: &str) -> Result<()> {
    if value.trim().is_empty() { Err(format!("{label}を入れてください")) } else { Ok(()) }
}

pub(crate) fn web_url(value: &str) -> Result<()> {
    match url::Url::parse(value) {
        Ok(u) if matches!(u.scheme(), "http" | "https") => Ok(()),
        _ => Err(format!("URLは http か https で始めてください(「{value}」)")),
    }
}

pub(crate) fn is_id(id: &str, prefix: char) -> bool {
    id.strip_prefix(prefix).is_some_and(|n| n.len() >= 2 && n.chars().all(|c| c.is_ascii_digit()))
}

fn next_id<'a>(prefix: char, width: usize, ids: impl Iterator<Item = &'a str>) -> String {
    let max = ids.filter_map(|id| id.strip_prefix(prefix)?.parse::<u32>().ok()).max().unwrap_or(0);
    format!("{prefix}{:0width$}", max + 1)
}

impl Store {
    pub fn open(root: &Path) -> Result<Self> {
        let store = Self { root: io(root.canonicalize(), root)? };
        for dir in ["data", "sources", "topics"] {
            if !store.root.join(dir).is_dir() {
                return Err(format!(
                    "optreeのデータフォルダではありません({dir} フォルダがありません)"
                ));
            }
        }
        Ok(store)
    }

    /// 空のデータフォルダを作る。中身のあるフォルダには書かない
    pub fn create(root: &Path) -> Result<Self> {
        io(fs::create_dir_all(root), root)?;
        let occupied = io(fs::read_dir(root), root)?
            .filter_map(|e| e.ok())
            .any(|e| !matches!(e.file_name().to_str(), Some(".DS_Store" | "desktop.ini")));
        if occupied {
            return Err("空のフォルダを選んでください".into());
        }
        for dir in ["data", "sources", "topics", "screenshots"] {
            io(fs::create_dir_all(root.join(dir)), root)?;
        }
        write(&root.join("README.md"), include_str!("../template/README.md"))?;
        write(&root.join("data/README.md"), include_str!("../template/data.md"))?;
        write(&root.join("sources/README.md"), include_str!("../template/sources.md"))?;
        write(&root.join("topics/README.md"), include_str!("../template/topics.md"))?;
        write(&root.join("screenshots/README.md"), include_str!("../template/screenshots.md"))?;
        Self::open(root)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// アプリとMCPサーバーは別プロセスなので、書き込みはファイルのロックで順番にする
    pub(crate) fn lock(&self) -> Result<File> {
        let mut hasher = DefaultHasher::new();
        self.root.hash(&mut hasher);
        let path = std::env::temp_dir().join(format!("optree-{:016x}.lock", hasher.finish()));
        let file = io(OpenOptions::new().create(true).truncate(false).write(true).open(&path), &path)?;
        io(file.lock(), &path)?;
        Ok(file)
    }

    /// フォルダの外を指すパスとmd以外を拒む
    fn doc_path(&self, relative: &str) -> Result<PathBuf> {
        let path = Path::new(relative);
        let inside = path.components().all(|c| matches!(c, Component::Normal(_)));
        let hidden = path.components().any(|c| c.as_os_str().to_string_lossy().starts_with('.'));
        if !inside || hidden || relative.contains(['\\', ':']) || path.extension().is_none_or(|e| e != "md") {
            return Err(format!("開けないファイルです: {relative}"));
        }
        let full = self.root.join(path);
        let parent = full.parent().unwrap_or(&self.root);
        if !io(parent.canonicalize(), parent)?.starts_with(&self.root)
            || full.is_symlink()
        {
            return Err(format!("データフォルダの外は開けません: {relative}"));
        }
        Ok(full)
    }

    pub fn read_doc(&self, relative: &str) -> Result<String> {
        read(&self.doc_path(relative)?)
    }

    /// base は編集を始めたときの中身。その後に変わっていたら上書きしない
    pub fn write_doc(&self, relative: &str, base: &str, text: &str) -> Result<()> {
        let path = self.doc_path(relative)?;
        let _lock = self.lock()?;
        if read(&path)? != base.replace("\r\n", "\n") {
            return Err("編集中にファイルが変わりました。開き直してから編集してください".into());
        }
        write(&path, &text.replace("\r\n", "\n"))
    }

    pub fn snapshot(&self) -> Result<Snapshot> {
        let mut problems = Vec::new();
        let items = self.items(&mut problems)?;
        let topics = self.topics(&mut problems)?;
        let opinions = self.opinions(&mut problems)?;
        let highlights = self.highlights(&mut problems);
        Ok(Snapshot {
            root: self.root.to_string_lossy().into_owned(),
            topics,
            items,
            sources: self.sources()?,
            opinions,
            highlights,
            captures: self.captures(),
            problems,
        })
    }

    fn items(&self, problems: &mut Vec<String>) -> Result<Vec<Item>> {
        let dir = self.root.join("data");
        let mut items = Vec::new();
        for entry in io(fs::read_dir(&dir), &dir)?.filter_map(|e| e.ok()) {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(id) = name.strip_suffix(".md").filter(|id| is_id(id, 'D')) else { continue };
            match read(&entry.path()).and_then(|text| self.parse_item(id, &text)) {
                Ok(item) => items.push(item),
                Err(e) => problems.push(format!("data/{name}: {e}")),
            }
        }
        items.sort_by_key(|i| i.id[1..].parse::<u32>().unwrap_or(u32::MAX));
        Ok(items)
    }

    fn parse_item(&self, id: &str, text: &str) -> Result<Item> {
        let (fields, body) = front_matter(text).ok_or("前書きを読めません")?;
        let get = |key: &str| {
            fields.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()).unwrap_or_default()
        };
        if get("id") != id {
            return Err(format!("ファイル名とidが違います(id: {})", get("id")));
        }
        let title = body.lines().find_map(|l| l.strip_prefix("# ")).unwrap_or(id).trim().to_string();
        let content: Vec<&str> = body
            .lines()
            .filter(|l| !l.starts_with("# ") && !l.starts_with("情報源: ") && !l.starts_with("[スクリーンショット]"))
            .collect();
        let shot = get("screenshot");
        let screenshot = Path::new(&shot)
            .file_name()
            .filter(|n| *n == shot.as_str())
            .filter(|n| self.root.join("screenshots").join(n).is_file())
            .map(|_| format!("screenshots/{shot}"));
        Ok(Item {
            id: id.into(),
            topic: get("topic"),
            kind: get("kind"),
            reliability: get("reliability"),
            source: get("source"),
            date: get("date"),
            url: get("url"),
            retrieved: get("retrieved"),
            screenshot,
            checked: Some(get("checked")).filter(|c| !c.is_empty()),
            title,
            body: content.join("\n").trim().to_string(),
        })
    }

    fn sources(&self) -> Result<Vec<Source>> {
        let text = read(&self.root.join("sources/README.md"))?;
        let mut sources = Vec::new();
        for table in tables(&text) {
            for row in table.rows.iter().filter(|r| r.len() >= 5 && is_id(&r[0], 'S')) {
                let link = LINK.captures(&row[1]);
                sources.push(Source {
                    id: row[0].clone(),
                    name: link.as_ref().map_or_else(|| row[1].clone(), |c| c[1].to_string()),
                    url: link.map(|c| c[2].to_string()).unwrap_or_default(),
                    provides: row[2].clone(),
                    reliability: row[3].clone(),
                    status: row[4].split([':', ':']).next().unwrap_or_default().trim().to_string(),
                    category: table.heading.clone(),
                });
            }
        }
        Ok(sources)
    }

    fn topics(&self, problems: &mut Vec<String>) -> Result<Vec<Topic>> {
        let text = read(&self.root.join("topics/README.md"))?;
        let mut topics = Vec::new();
        for table in tables(&text).iter().filter(|t| t.header.iter().any(|h| h == "トピック")) {
            for row in &table.rows {
                let get = |name: &str| {
                    let at = table.header.iter().position(|h| h == name);
                    at.and_then(|i| row.get(i)).cloned().unwrap_or_default()
                };
                let id = get("番号");
                let Some(dir) = self.topic_dir(&id) else {
                    problems.push(format!("topics/README.md: {id} のフォルダがありません"));
                    continue;
                };
                let mut files: Vec<String> = io(fs::read_dir(&dir), &dir)?
                    .filter_map(|e| Some(e.ok()?.file_name().to_string_lossy().into_owned()))
                    .filter(|n| n.ends_with(".md") && !n.starts_with('.'))
                    .collect();
                files.sort();
                topics.push(Topic {
                    branches: self.branches(&dir)?,
                    dir: format!("topics/{}", dir.file_name().unwrap_or_default().to_string_lossy()),
                    title: plain(&get("トピック")),
                    priority: get("優先度"),
                    next: plain(&get("次の動き")),
                    reason: plain(&get("関わる理由")),
                    status: plain(&get("状態")),
                    id,
                    files,
                });
            }
        }
        Ok(topics)
    }

    fn topic_dir(&self, id: &str) -> Option<PathBuf> {
        if !is_id(id, 'T') {
            return None;
        }
        fs::read_dir(self.root.join("topics"))
            .ok()?
            .filter_map(|e| e.ok())
            .find(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                e.path().is_dir() && name.strip_prefix(id).is_some_and(|r| r.is_empty() || r.starts_with('-'))
            })
            .map(|e| e.path())
    }

    fn branches(&self, dir: &Path) -> Result<Vec<Branch>> {
        let mut branches: Vec<Branch> = Vec::new();
        for name in ["positions.md", "README.md"] {
            let path = dir.join(name);
            if !path.is_file() {
                continue;
            }
            for table in tables(&read(&path)?) {
                let head: Vec<&str> = table.header.iter().map(String::as_str).collect();
                let confirmed = match head[..] {
                    ["立場", _, ..] if head.contains(&"データ") => true,
                    ["考え方", "まず確かめる情報源", ..] => false,
                    _ => continue,
                };
                for row in table.rows.iter().filter(|r| r.len() >= 2) {
                    let found = refs(&row[1..].join(" "));
                    if !confirmed {
                        branches.push(Branch { stance: plain(&row[0]), confirmed, holders: vec![], refs: found });
                        continue;
                    }
                    let stance = plain(&row[1]);
                    let reason = if head.len() > 3 { row.get(2).map(|r| plain(r)).unwrap_or_default() } else { String::new() };
                    let short = NOTE.replace_all(&stance, "").trim().to_string();
                    let key = if short.is_empty() { stance.clone() } else { short };
                    let holder = Holder { name: plain(&row[0]), stance, reason, refs: found.clone() };
                    match branches.iter_mut().find(|b| b.confirmed && b.stance == key) {
                        Some(branch) => {
                            branch.refs.extend(found.into_iter().filter(|r| !branch.refs.contains(r)).collect::<Vec<_>>());
                            branch.holders.push(holder);
                        }
                        None => branches.push(Branch { stance: key, confirmed, holders: vec![holder], refs: found }),
                    }
                }
            }
            if !branches.is_empty() {
                break;
            }
        }
        Ok(branches)
    }

    pub fn add_item(&self, new: &NewItem) -> Result<String> {
        one_of(&new.kind, &KINDS, "種類")?;
        one_of(&new.reliability, &RELIABILITIES, "信頼度")?;
        required(&new.title, "題名")?;
        required(&new.body, "内容")?;
        if !new.url.is_empty() {
            web_url(&new.url)?;
        }
        let _lock = self.lock()?;
        let topic_dir = self.topic_dir(&new.topic).ok_or(format!("トピック {} がありません", new.topic))?;
        let sources = self.sources()?;
        let source = sources.iter().find(|s| s.id == new.source).ok_or(format!("情報源 {} がありません", new.source))?;

        let dir = self.root.join("data");
        let names: Vec<String> = io(fs::read_dir(&dir), &dir)?
            .filter_map(|e| Some(e.ok()?.file_name().to_string_lossy().strip_suffix(".md")?.to_string()))
            .collect();
        let id = next_id('D', 3, names.iter().map(String::as_str));
        let title = new.title.split_whitespace().collect::<Vec<_>>().join(" ");
        let note = if new.note.trim().is_empty() { "特になし。" } else { new.note.trim() };
        let page = if new.url.is_empty() { String::new() } else { format!("[元のページ]({}) / ", new.url) };
        let text = format!(
            "---\nid: {id}\ntopic: {}\nkind: {}\nreliability: {}\nsource: {}\ndate: {}\nurl: {}\nretrieved: {}\nscreenshot: {NOT_CAPTURED}\n---\n# {title}\n\n{}\n\n**注意**: {note}\n\n情報源: [{} {}](../sources/README.md) / {page}[トピック](../topics/{}/README.md)\n",
            new.topic, new.kind, new.reliability, new.source, quote(&new.date), quote(&new.url), today(),
            new.body.trim().replace("\r\n", "\n"), source.id, source.name,
            topic_dir.file_name().unwrap_or_default().to_string_lossy(),
        );
        let path = dir.join(format!("{id}.md"));
        let mut file = io(OpenOptions::new().write(true).create_new(true).open(&path), &path)?;
        io(file.write_all(text.as_bytes()), &path)?;

        let row = format!(
            "| {id} | {} | {} | {} | [{}]({id}.md) | {} |",
            new.kind, new.reliability, cell(&new.date), cell(&title), new.source
        );
        self.append_row("data/README.md", |t| t.header.first().is_some_and(|h| h == "番号"), &row)?;
        self.mark_source_used(&new.source, &id)?;
        Ok(id)
    }

    pub(crate) fn append_row(&self, relative: &str, pick: impl Fn(&Table) -> bool, row: &str) -> Result<()> {
        let path = self.root.join(relative);
        let text = read(&path)?;
        let table = tables(&text).into_iter().rfind(|t| pick(t)).ok_or(format!("{relative} に表がありません"))?;
        write(&path, &insert_line(&text, table.end, row))
    }

    fn mark_source_used(&self, source: &str, item: &str) -> Result<()> {
        let path = self.root.join("sources/README.md");
        let text = read(&path)?;
        let link = format!("[{item}](../data/{item}.md)");
        let start = format!("| {source} |");
        let lines: Vec<String> = text
            .lines()
            .map(|line| {
                if !line.starts_with(&start) {
                    return line.to_string();
                }
                let trimmed = line.trim_end().trim_end_matches('|').trim_end();
                let (front, status) = trimmed.rsplit_once('|').unwrap_or((trimmed, ""));
                if status.contains("使用中") && status.contains("](") {
                    format!("{trimmed}、{link} |")
                } else {
                    format!("{front}| 使用中: {link} |")
                }
            })
            .collect();
        write(&path, &(lines.join("\n") + "\n"))
    }

    pub fn update_item(&self, id: &str, patch: &ItemPatch) -> Result<()> {
        if !is_id(id, 'D') {
            return Err(format!("データの番号ではありません: {id}"));
        }
        if let Some(kind) = &patch.kind {
            one_of(kind, &KINDS, "種類")?;
        }
        if let Some(reliability) = &patch.reliability {
            one_of(reliability, &RELIABILITIES, "信頼度")?;
        }
        let _lock = self.lock()?;
        let path = self.root.join(format!("data/{id}.md"));
        let mut text = read(&path)?;
        for (key, value) in [("kind", &patch.kind), ("reliability", &patch.reliability)] {
            if let Some(value) = value {
                text = set_field(&text, key, Some(value))?;
            }
        }
        if let Some(checked) = patch.checked {
            text = set_field(&text, "checked", checked.then(today).as_deref())?;
        }
        write(&path, &text)?;

        // 一覧の表も合わせる
        let list = self.root.join("data/README.md");
        let start = format!("| {id} |");
        let lines: Vec<String> = read(&list)?
            .lines()
            .map(|line| match line.starts_with(&start).then(|| split_row(line)).flatten() {
                Some(mut cells) if cells.len() >= 3 => {
                    if let Some(kind) = &patch.kind {
                        cells[1] = kind.clone();
                    }
                    if let Some(reliability) = &patch.reliability {
                        cells[2] = reliability.clone();
                    }
                    format!("| {} |", cells.iter().map(|c| cell(c)).collect::<Vec<_>>().join(" | "))
                }
                _ => line.to_string(),
            })
            .collect();
        write(&list, &(lines.join("\n") + "\n"))
    }

    pub fn attach_image(&self, id: &str, extension: &str, bytes: &[u8]) -> Result<String> {
        if !is_id(id, 'D') {
            return Err(format!("データの番号ではありません: {id}"));
        }
        let extension = extension.to_lowercase();
        one_of(&extension, &IMAGE_EXTENSIONS, "画像の形式")?;
        let _lock = self.lock()?;
        let path = self.root.join(format!("data/{id}.md"));
        let text = read(&path)?;
        let dir = self.root.join("screenshots");
        io(fs::create_dir_all(&dir), &dir)?;
        // 前の画像は証拠なので消さず、同じ日の2枚目からは番号を付ける
        let base = format!("{id}_{}", today());
        let name = (1..)
            .map(|n| if n == 1 { format!("{base}.{extension}") } else { format!("{base}_{n}.{extension}") })
            .find(|n| !dir.join(n).exists())
            .unwrap();
        io(fs::write(dir.join(&name), bytes), &dir)?;

        let mut text = set_field(&text, "screenshot", Some(&name))?;
        let link = format!("[スクリーンショット](../screenshots/{name})");
        text = match text.lines().find(|l| l.starts_with("[スクリーンショット](")).map(String::from) {
            Some(old) => text.replace(&old, &link),
            None => match text.rfind("\n情報源: ") {
                Some(at) => format!("{}\n{link}\n{}", &text[..at], &text[at..]),
                None => format!("{}\n\n{link}\n", text.trim_end()),
            },
        };
        write(&path, &text)?;
        let list = dir.join("README.md");
        if list.is_file() {
            let line = format!("- [{name}]({name}): [{id}](../data/{id}.md)\n");
            write(&list, &(read(&list)?.trim_end().to_string() + "\n" + &line))?;
        }
        Ok(name)
    }

    pub fn add_source(&self, new: &NewSource) -> Result<String> {
        required(&new.name, "名前")?;
        required(&new.category, "分類")?;
        one_of(&new.reliability, &RELIABILITIES, "信頼度")?;
        web_url(&new.url)?;
        let _lock = self.lock()?;
        let sources = self.sources()?;
        if let Some(same) = sources.iter().find(|s| s.url == new.url) {
            return Err(format!("同じURLの情報源があります: {} {}", same.id, same.name));
        }
        let id = next_id('S', 2, sources.iter().map(|s| s.id.as_str()));
        let row = format!(
            "| {id} | [{}]({}) | {} | {} | 候補 |",
            cell(&new.name), new.url, cell(&new.provides), new.reliability
        );
        let category = cell(&new.category);
        if sources.iter().any(|s| s.category == category) {
            self.append_row("sources/README.md", |t| t.heading == category, &row)?;
        } else {
            let path = self.root.join("sources/README.md");
            let text = read(&path)?;
            let section = format!(
                "\n\n## {category}\n\n| 番号 | 情報源 | 取れるデータ | 基本の信頼度 | 状態 |\n|---|---|---|---|---|\n{row}\n"
            );
            write(&path, &(text.trim_end().to_string() + &section))?;
        }
        Ok(id)
    }

    pub fn add_topic(&self, new: &NewTopic) -> Result<String> {
        required(&new.title, "題名")?;
        one_of(&new.priority, &PRIORITIES, "優先度")?;
        let slug_ok = !new.slug.starts_with('-')
            && new.slug.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !slug_ok {
            return Err("フォルダ名は英小文字、数字、ハイフンで書いてください".into());
        }
        let _lock = self.lock()?;
        let dir = self.root.join("topics");
        let names: Vec<String> = io(fs::read_dir(&dir), &dir)?
            .filter_map(|e| Some(e.ok()?.file_name().to_string_lossy().split('-').next()?.to_string()))
            .collect();
        let id = next_id('T', 3, names.iter().map(String::as_str));
        let title = cell(&new.title);
        let next = if new.next.trim().is_empty() { "未調査".into() } else { cell(&new.next) };
        let folder = if new.slug.is_empty() { id.clone() } else { format!("{id}-{}", new.slug) };
        io(fs::create_dir(dir.join(&folder)), &dir)?;
        write(
            &dir.join(&folder).join("README.md"),
            &format!("# {id} {title}\n\n優先度: {} / 次の動き: {next}\n\n## 今わかっていること\n\nまだ調べていない。\n", new.priority),
        )?;
        let row = format!(
            "| {} | {id} | [{title}](./{folder}/README.md) | {next} | {} | 入口だけ作成 |",
            new.priority, cell(&new.reason)
        );
        self.append_row("topics/README.md", |t| t.header.iter().any(|h| h == "トピック"), &row)?;
        Ok(id)
    }

    pub fn add_position(&self, new: &NewPosition) -> Result<()> {
        required(&new.holder, "立場を取る人や団体")?;
        required(&new.stance, "考え方")?;
        if new.refs.is_empty() {
            return Err("根拠になるデータの番号を1つ以上付けてください".into());
        }
        let _lock = self.lock()?;
        let dir = self.topic_dir(&new.topic).ok_or(format!("トピック {} がありません", new.topic))?;
        for id in &new.refs {
            if !is_id(id, 'D') || !self.root.join(format!("data/{id}.md")).is_file() {
                return Err(format!("データ {id} がありません"));
            }
        }
        let links = new.refs.iter().map(|d| format!("[{d}](../../data/{d}.md)")).collect::<Vec<_>>().join(" ");
        let is_positions = |t: &Table| {
            t.header.first().is_some_and(|h| h == "立場") && t.header.iter().any(|h| h == "データ")
        };
        for name in ["positions.md", "README.md"] {
            let path = dir.join(name);
            let Ok(text) = read(&path) else { continue };
            let Some(table) = tables(&text).into_iter().find(is_positions) else { continue };
            let last = table.header.len() - 1;
            let row: Vec<String> = (0..=last)
                .map(|i| match i {
                    0 => cell(&new.holder),
                    1 if last == 2 && !new.reason.trim().is_empty() => cell(&format!("{}。{}", new.stance, new.reason)),
                    1 => cell(&new.stance),
                    i if i == last => links.clone(),
                    2 => cell(&new.reason),
                    _ => String::new(),
                })
                .collect();
            return write(&path, &insert_line(&text, table.end, &format!("| {} |", row.join(" | "))));
        }
        write(
            &dir.join("positions.md"),
            &format!(
                "# 立場の一覧\n\n順番に優劣の意味はない。\n\n| 立場 | 考え方 | 主な理由 | データ |\n|---|---|---|---|\n| {} | {} | {} | {links} |\n",
                cell(&new.holder), cell(&new.stance), cell(&new.reason)
            ),
        )
    }

    fn opinions(&self, problems: &mut Vec<String>) -> Result<Vec<Opinion>> {
        let dir = self.root.join("opinions");
        let mut opinions = Vec::new();
        let Ok(topics) = fs::read_dir(&dir) else { return Ok(opinions) };
        for folder in topics.filter_map(|e| e.ok()) {
            let topic = folder.file_name().to_string_lossy().into_owned();
            if !is_id(&topic, 'T') || !folder.path().is_dir() {
                continue;
            }
            for entry in io(fs::read_dir(folder.path()), &folder.path())?.filter_map(|e| e.ok()) {
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') || !name.ends_with(".md") {
                    continue;
                }
                let file = format!("opinions/{topic}/{name}");
                let text = read(&entry.path())?;
                let Some((fields, body)) = front_matter(&text) else {
                    problems.push(format!("{file}: 前書きを読めません"));
                    continue;
                };
                let get = |key: &str| {
                    fields.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()).unwrap_or_default()
                };
                let part = |heading: &str| {
                    let start = format!("## {heading}");
                    let lines = body.lines().skip_while(|l| *l != start).skip(1);
                    lines.take_while(|l| !l.starts_with("## ")).collect::<Vec<_>>().join("\n").trim().to_string()
                };
                opinions.push(Opinion {
                    topic: topic.clone(),
                    date: get("date"),
                    next_review: get("next_review"),
                    refs: refs(&get("refs")),
                    view: part("考え"),
                    reason: part("理由"),
                    doubt: part("迷っていること"),
                    change: part("前回から変わったこと"),
                    file,
                });
            }
        }
        // 同じ日の2件目以降は 2026-01-02-02.md のように続くので、名前の順が書いた順になる
        opinions.sort_by(|a, b| a.file.trim_end_matches(".md").cmp(b.file.trim_end_matches(".md")));
        Ok(opinions)
    }

    pub fn add_opinion(&self, new: &NewOpinion) -> Result<String> {
        required(&new.view, "考え")?;
        if !new.next_review.is_empty() && chrono::NaiveDate::parse_from_str(&new.next_review, "%Y-%m-%d").is_err() {
            return Err("見直す日は 2026-01-31 の形で書いてください".into());
        }
        let _lock = self.lock()?;
        self.topic_dir(&new.topic).ok_or(format!("トピック {} がありません", new.topic))?;
        for id in &new.refs {
            if !is_id(id, 'D') || !self.root.join(format!("data/{id}.md")).is_file() {
                return Err(format!("データ {id} がありません"));
            }
        }
        let dir = self.root.join("opinions").join(&new.topic);
        io(fs::create_dir_all(&dir), &dir)?;
        let date = today();
        let name = (1..)
            .map(|n| if n == 1 { format!("{date}.md") } else { format!("{date}-{n:02}.md") })
            .find(|n| !dir.join(n).exists())
            .unwrap();
        let mut text = format!(
            "---\ntopic: {}\ndate: {date}\nnext_review: {}\nrefs: {}\n---\n# 自分の意見\n",
            new.topic, new.next_review, new.refs.join(" ")
        );
        for (heading, part) in [
            ("考え", &new.view),
            ("理由", &new.reason),
            ("迷っていること", &new.doubt),
            ("前回から変わったこと", &new.change),
        ] {
            // 本文の見出しが、区切りの見出しと混ざらないようにする
            let part = part.replace("\r\n", "\n");
            let part: Vec<String> = part
                .trim()
                .lines()
                .map(|l| if l.starts_with("## ") { format!("#{l}") } else { l.to_string() })
                .collect();
            if !part.is_empty() {
                text.push_str(&format!("\n## {heading}\n\n{}\n", part.join("\n")));
            }
        }
        write(&dir.join(&name), &text)?;
        Ok(format!("opinions/{}/{name}", new.topic))
    }
}
