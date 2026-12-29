//! ノード(mdと画像)を読み書きする中核。
//! 画面の操作もチャットからの操作(MCP)も、必ずここを通る。
//!
//! 1ノードは1ファイル(nodes/N001.md)。ほかのノードは番号で参照し、参照は指す側に書く。
//! 争点は1つのトピックに、意見は1つの争点に固定し、ほかの場所からは参照できない。

use crate::candidates::Candidate;
use crate::legacy;
use crate::marks::{Capture, Highlight};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

pub type Result<T> = std::result::Result<T, String>;

pub const TOPIC: &str = "トピック";
pub const ISSUE: &str = "争点";
/// 争点への答え。ほかの人の意見は発言者を1人だけ参照し、利用者自身の意見は who に「自分」と書く
pub const OPINION: &str = "意見";
/// 意見を言った組織か人。同じ発言者は1つだけにし、いくつの意見からでも参照する
pub const SPEAKER: &str = "発言者";
/// 意見を支える事実や主張。出どころの情報源を必ず持つ
pub const INFO: &str = "根拠";
pub const SOURCE: &str = "情報源";
pub const KINDS: [&str; 6] = [TOPIC, ISSUE, OPINION, SPEAKER, INFO, SOURCE];
pub const SPEAKER_TYPES: [&str; 2] = ["組織", "人"];

/// 利用者自身の意見の who
pub const ME: &str = "自分";

/// トピック全体への賛否も、争点の1つとして扱う
pub const WHOLE: &str = "全体としてどうするか";

/// 情報を整理して書いた文書。原本を持たないので、情報源と信頼度は無くてよい
pub const DIGEST: &str = "まとめ";
pub const TYPES: [&str; 7] = ["事実", "数値", "主張", "感情", "歴史", "文化・宗教", DIGEST];
pub const RELIABILITIES: [&str; 3] = ["A", "B", "C"];
const PRIORITIES: [&str; 3] = ["高", "中", "低"];
const IMAGE_EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "webp", "gif"];

pub const BRANCH: &str = "枝";
pub const FROM: &str = "出どころ";
pub const BASIS: &str = "根拠";

static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"N\d{3,}").unwrap());
pub(crate) static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[([^\]]*)\]\(([^)]*)\)").unwrap());

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Ref {
    pub label: String,
    pub to: String,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Node {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub body: String,
    /// 争点が属するトピックか、意見が属する争点。普通のノードには無い
    pub fixed: Option<String>,
    pub refs: Vec<Ref>,
    /// 種類ごとの項目(url、reliability など)。知らない項目も消さずに持つ
    pub fields: BTreeMap<String, String>,
    /// 原本の画像。データフォルダからの相対パス
    pub image: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub root: String,
    /// 開いたときに、前の形のデータを直したか。folder はノードの前の形、kinds は種類の分け方が前の形
    pub migrated: Option<&'static str>,
    pub nodes: Vec<Node>,
    pub highlights: Vec<Highlight>,
    pub captures: Vec<Capture>,
    pub candidates: Vec<Candidate>,
    /// プロフィールを書いてあるか。中身は画面の一覧には渡さない
    pub profile: bool,
    /// 読めなかったファイルや、行き先の無い参照。黙って隠さず画面に出す
    pub problems: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct NewNode {
    pub kind: String,
    pub title: String,
    pub body: String,
    pub fields: BTreeMap<String, String>,
    /// 参照するノードの番号。関係の名前は種類から決まる
    pub refs: Vec<String>,
    /// 枝を出す元。争点では固定するトピック、意見では固定する争点
    pub parent: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct NodePatch {
    pub title: Option<String>,
    pub body: Option<String>,
    /// 編集を始めたときの本文。その後に変わっていたら上書きしない
    pub base: Option<String>,
    /// 空の文字にすると項目を消す
    pub fields: BTreeMap<String, String>,
    /// true で今日の日付を記録し、false で取り消す
    pub checked: Option<bool>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct NewOpinion {
    pub issue: String,
    pub view: String,
    pub reason: String,
    pub doubt: String,
    pub change: String,
    pub refs: Vec<String>,
    pub review: String,
}

#[derive(Debug, Clone)]
pub struct Store {
    root: PathBuf,
    migrated: Option<&'static str>,
}

pub fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

pub(crate) fn io<T>(result: std::io::Result<T>, path: &Path) -> Result<T> {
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

pub(crate) struct Table {
    pub(crate) heading: String,
    pub(crate) header: Vec<String>,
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

pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 前書きの値。YAMLとして意味が変わりうる文字があるときだけ引用符で囲む
fn quote(text: &str) -> String {
    let text = one_line(text);
    let plain = !text.is_empty()
        && text.chars().next().is_some_and(char::is_alphanumeric)
        && !text.contains([':', '#', '"', '\'', '\\']);
    if plain { text } else { format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"")) }
}

pub(crate) fn unquote(text: &str) -> String {
    let text = text.trim();
    let Some(inner) = text.strip_prefix('"').and_then(|t| t.strip_suffix('"')) else { return text.to_string() };
    let (mut out, mut escaped) = (String::new(), false);
    for c in inner.chars() {
        if c == '\\' && !escaped {
            escaped = true;
        } else {
            out.push(c);
            escaped = false;
        }
    }
    out
}

/// 前書きの種類が、前の名前のままか
fn has_old_kind(text: &str) -> bool {
    let kind = text.lines().skip(1).take_while(|l| *l != "---").find_map(|l| l.strip_prefix("kind:"));
    kind.is_some_and(|k| ["立場", "自分の意見", "情報"].contains(&unquote(k).as_str()))
}

/// 発言者のノードが無かったころの、ほかの人の意見か
fn is_nameless(node: &Node) -> bool {
    node.kind == OPINION && !is_mine(node) && node.fields.contains_key("who") && speaker_of(node).is_none()
}

/// 名前だけで組織と分かるか。いくつかの名前を並べたものや、説明の付いたものは決めつけない
fn is_organization(name: &str) -> bool {
    const ENDS: [&str; 16] =
        ["党", "会", "省", "庁", "府", "県", "市", "町", "村", "区", "連合", "連盟", "組合", "機構", "会議所", "新選組"];
    // 「〇〇の会」の「の」は、説明ではなく名前の一部
    !name.trim_end_matches("の会").contains(['、', '・', ',', '(', '(', 'の', 'と']) && ENDS.iter().any(|e| name.ends_with(e))
}

fn parse(id: &str, text: &str) -> Result<Node> {
    let rest = text.strip_prefix("---\n").ok_or("前書きがありません")?;
    let (head, body) = rest.split_once("\n---\n").or_else(|| Some((rest.strip_suffix("\n---")?, ""))).ok_or("前書きが閉じていません")?;
    let mut node = Node { body: body.trim().into(), ..Default::default() };
    let mut label: Option<String> = None;
    for line in head.lines().filter(|l| !l.trim().is_empty()) {
        // refs の下は「  名前: [N001, N002]」か、続く「  - N001」の形
        if label.is_some() && line.starts_with([' ', '-']) {
            let ids = match line.split_once(':') {
                Some((name, ids)) => {
                    label = Some(name.trim().trim_start_matches("- ").trim().into());
                    ids
                }
                None => line,
            };
            let label = label.clone().unwrap_or_default();
            node.refs.extend(ID.find_iter(ids).map(|m| Ref { label: label.clone(), to: m.as_str().into() }));
            continue;
        }
        label = None;
        let (key, value) = line.split_once(':').ok_or(format!("前書きに読めない行があります: {line}"))?;
        let value = unquote(value);
        match key.trim() {
            "id" if value != id => return Err(format!("ファイル名とidが違います(id: {value})")),
            "id" => node.id = value,
            "kind" => match value.as_str() {
                // 前の種類の名前
                "立場" => node.kind = OPINION.into(),
                "自分の意見" => {
                    node.kind = OPINION.into();
                    node.fields.insert("who".into(), ME.into());
                }
                "情報" => node.kind = INFO.into(),
                _ => node.kind = value,
            },
            "title" => node.title = value,
            "fixed" => node.fixed = Some(value).filter(|v| !v.is_empty()),
            "refs" => label = Some(BRANCH.into()),
            key if key.starts_with([' ', '-']) || value.is_empty() && !line.trim_end().ends_with(['"', ':']) => {
                return Err(format!("前書きに読めない行があります: {line}"));
            }
            key => {
                node.fields.insert(key.into(), value);
            }
        }
    }
    if node.id.is_empty() {
        return Err("idがありません".into());
    }
    one_of(&node.kind, &KINDS, "kind")?;
    Ok(node)
}

pub(crate) fn render(node: &Node) -> String {
    let mut text = format!("---\nid: {}\nkind: {}\ntitle: {}\n", node.id, node.kind, quote(&node.title));
    if let Some(topic) = &node.fixed {
        text.push_str(&format!("fixed: {topic}\n"));
    }
    for (key, value) in node.fields.iter().filter(|(_, v)| !v.trim().is_empty()) {
        text.push_str(&format!("{key}: {}\n", quote(value)));
    }
    if !node.refs.is_empty() {
        text.push_str("refs:\n");
        let mut labels: Vec<&str> = Vec::new();
        for r in &node.refs {
            if !labels.contains(&r.label.as_str()) {
                labels.push(&r.label);
            }
        }
        for label in labels {
            let ids: Vec<&str> = node.refs.iter().filter(|r| r.label == label).map(|r| r.to.as_str()).collect();
            text.push_str(&format!("  {label}: [{}]\n", ids.join(", ")));
        }
    }
    let body = node.body.replace("\r\n", "\n");
    text.push_str(&format!("---\n\n{}\n", body.trim()));
    text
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

pub(crate) fn is_id(id: &str) -> bool {
    id.strip_prefix('N').is_some_and(|n| n.len() >= 3 && n.chars().all(|c| c.is_ascii_digit()))
}

/// 固定する先の種類。普通のノードでは None
pub fn home_of(kind: &str) -> Option<&'static str> {
    match kind {
        ISSUE => Some(TOPIC),
        OPINION => Some(ISSUE),
        _ => None,
    }
}

/// 関係の名前は、指す側と指される側の種類から決まる
fn label_for(from: &str, to: &str) -> &'static str {
    match (from, to) {
        (_, SOURCE) => FROM,
        (_, SPEAKER) => SPEAKER,
        (ISSUE | OPINION, INFO) => BASIS,
        _ => BRANCH,
    }
}

/// 利用者自身の意見か
pub fn is_mine(node: &Node) -> bool {
    node.kind == OPINION && node.fields.get("who").is_some_and(|w| w == ME)
}

/// ほかの人の意見の発言者
fn speaker_of(node: &Node) -> Option<&str> {
    node.refs.iter().find(|r| r.label == SPEAKER).map(|r| r.to.as_str())
}

/// 項目の中身が、種類ごとの決まりに合っているか
fn check(node: &Node) -> Result<()> {
    let get = |key: &str| node.fields.get(key).map(String::as_str).unwrap_or_default();
    required(&node.title, "題名")?;
    if !get("url").is_empty() {
        web_url(get("url"))?;
    }
    if !get("review").is_empty() && chrono::NaiveDate::parse_from_str(get("review"), "%Y-%m-%d").is_err() {
        return Err("見直す日は 2026-01-31 の形で書いてください".into());
    }
    match node.kind.as_str() {
        TOPIC if !get("priority").is_empty() => one_of(get("priority"), &PRIORITIES, "優先度"),
        INFO => {
            one_of(get("type"), &TYPES, "根拠の区別")?;
            if get("type") == DIGEST && get("reliability").is_empty() {
                return Ok(());
            }
            one_of(get("reliability"), &RELIABILITIES, "信頼度")
        }
        SPEAKER if node.title == ME => Err("利用者自身は、発言者に加えません".into()),
        // 前のデータから移した発言者は、組織か人かが分からないことがある
        SPEAKER if !get("type").is_empty() => one_of(get("type"), &SPEAKER_TYPES, "発言者の種別"),
        SOURCE => {
            required(get("url"), "URL")?;
            required(get("category"), "分類")?;
            one_of(get("reliability"), &RELIABILITIES, "信頼度")
        }
        _ => Ok(()),
    }
}

impl Store {
    pub fn open(root: &Path) -> Result<Self> {
        let mut store = Self { root: io(root.canonicalize(), root)?, migrated: None };
        if !store.root.join("nodes").is_dir() {
            if !legacy::is_legacy(&store.root) {
                return Err("optreeのデータフォルダではありません(nodes フォルダがありません)".into());
            }
            // 前の形のフォルダ。元のファイルには触らず、nodes に写しを作る
            let _lock = store.lock()?;
            if !store.root.join("nodes").is_dir() {
                legacy::migrate(&store.root)?;
                store.migrated = Some("folder");
            }
        }
        {
            let _lock = store.lock()?;
            store.renew()?;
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
        write(&root.join("README.md"), include_str!("../template/README.md"))?;
        io(fs::create_dir(root.join("nodes")), root)?;
        write(&root.join("nodes/README.md"), include_str!("../template/nodes.md"))?;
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

    pub fn snapshot(&self) -> Result<Snapshot> {
        let mut problems = Vec::new();
        let mut nodes = self.nodes(&mut problems)?;
        // 画面と検索で使えるように、発言者の名前を意見に添える。ファイルには書かない
        let names: BTreeMap<String, String> =
            nodes.iter().filter(|n| n.kind == SPEAKER).map(|n| (n.id.clone(), n.title.clone())).collect();
        for node in nodes.iter_mut().filter(|n| n.kind == OPINION) {
            if let Some(name) = speaker_of(node).and_then(|id| names.get(id)) {
                node.fields.insert("who".into(), name.clone());
            }
        }
        let known: HashSet<&str> = nodes.iter().map(|n| n.id.as_str()).collect();
        for node in &nodes {
            for to in node.refs.iter().map(|r| &r.to).chain(&node.fixed).filter(|to| !known.contains(to.as_str())) {
                problems.push(format!("nodes/{}.md: 参照している {to} がありません", node.id));
            }
            if let Some(home) = home_of(&node.kind)
                && !nodes.iter().any(|n| Some(&n.id) == node.fixed.as_ref() && n.kind == home)
            {
                problems.push(format!("nodes/{}.md: {} には、固定する{home}(fixed)が必要です", node.id, node.kind));
            }
        }
        let highlights = self.highlights(&mut problems);
        let root = self.root.to_string_lossy().into_owned();
        let candidates = self.candidates().unwrap_or_else(|e| {
            problems.push(e);
            vec![]
        });
        let profile = !self.profile()?.trim().is_empty();
        Ok(Snapshot { root, migrated: self.migrated, nodes, highlights, captures: self.captures(), candidates, profile, problems })
    }

    fn nodes(&self, problems: &mut Vec<String>) -> Result<Vec<Node>> {
        let dir = self.root.join("nodes");
        let mut nodes = Vec::new();
        for entry in io(fs::read_dir(&dir), &dir)?.filter_map(|e| e.ok()) {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(id) = name.strip_suffix(".md").filter(|id| is_id(id)) else { continue };
            match read(&entry.path()).and_then(|text| self.parse(id, &text)) {
                Ok(node) => nodes.push(node),
                Err(e) => problems.push(format!("nodes/{name}: {e}")),
            }
        }
        nodes.sort_by_key(|n| n.id[1..].parse::<u32>().unwrap_or(u32::MAX));
        Ok(nodes)
    }

    fn parse(&self, id: &str, text: &str) -> Result<Node> {
        let mut node = parse(id, text)?;
        let shot = node.fields.get("screenshot").cloned().unwrap_or_default();
        // 名前だけを受け付け、フォルダの外を指すものは無視する
        node.image = Path::new(&shot)
            .file_name()
            .filter(|n| *n == shot.as_str() && self.root.join("screenshots").join(n).is_file())
            .map(|_| format!("screenshots/{shot}"));
        Ok(node)
    }

    fn path(&self, id: &str) -> Result<PathBuf> {
        let path = self.root.join(format!("nodes/{id}.md"));
        if !is_id(id) || path.is_symlink() || !path.is_file() {
            return Err(format!("ノード {id} がありません"));
        }
        Ok(path)
    }

    pub fn node(&self, id: &str) -> Result<Node> {
        self.parse(id, &read(&self.path(id)?)?)
    }

    fn save(&self, node: &Node) -> Result<()> {
        write(&self.root.join(format!("nodes/{}.md", node.id)), &render(node))
    }

    /// 消したノードの番号は、スナップショットやハイライトと混ざらないように使い回さない
    fn next_id(&self) -> String {
        let names = ["nodes", "trash"].into_iter().filter_map(|d| fs::read_dir(self.root.join(d)).ok()).flatten();
        let max = names
            .filter_map(|e| e.ok()?.file_name().to_str()?.strip_prefix('N')?.strip_suffix(".md")?.parse::<u32>().ok())
            .max()
            .unwrap_or(0);
        format!("N{:03}", max + 1)
    }

    /// 指す先を確かめる。固定のノードは、ほかの場所からは指せない
    fn target(&self, from: &Node, to: &str) -> Result<Ref> {
        let node = self.node(to)?;
        if let Some(home) = home_of(&node.kind) {
            return Err(format!("{to} は{}なので、1つの{home}の中にだけ置けます", node.kind));
        }
        if from.id == to {
            return Err("自分自身は参照できません".into());
        }
        if from.kind == TOPIC && node.kind == TOPIC {
            return Err("トピックの下にトピックは置けません。答えが分かれる問いは争点に、別の話は新しいトピックにしてください".into());
        }
        if node.kind == SPEAKER && (from.kind != OPINION || is_mine(from)) {
            return Err("発言者は、ほかの人の意見からだけ参照できます".into());
        }
        Ok(Ref { label: label_for(&from.kind, &node.kind).into(), to: to.into() })
    }

    pub fn add_node(&self, new: &NewNode) -> Result<String> {
        one_of(&new.kind, &KINDS, "種類")?;
        if new.kind == OPINION && new.fields.contains_key("who") {
            return Err("だれの意見かは、発言者の番号で書いてください。利用者自身の意見は save_my_opinion で保存してください".into());
        }
        let _lock = self.lock()?;
        self.insert(new)
    }

    fn insert(&self, new: &NewNode) -> Result<String> {
        let mut node = Node {
            id: self.next_id(),
            kind: new.kind.clone(),
            title: one_line(&new.title),
            body: new.body.clone(),
            fields: new.fields.iter().map(|(k, v)| (k.clone(), one_line(v))).filter(|(_, v)| !v.is_empty()).collect(),
            ..Default::default()
        };
        if let Some(key) = node.fields.keys().find(|k| !k.chars().all(|c| c.is_ascii_lowercase()) || is_reserved(k)) {
            return Err(format!("使えない項目です: {key}"));
        }
        node.fields.insert("added".into(), today());
        for to in &new.refs {
            let r = self.target(&node, to)?;
            if !node.refs.contains(&r) {
                node.refs.push(r);
            }
        }
        check(&node)?;
        let has = |label: &str| node.refs.iter().any(|r| r.label == label);
        match node.kind.as_str() {
            INFO => {
                required(&node.body, "内容")?;
                if node.fields.get("type").is_none_or(|t| t != DIGEST) && !has(FROM) {
                    return Err("どの情報源のものかを、参照に入れてください".into());
                }
            }
            OPINION if !is_mine(&node) => {
                if node.refs.iter().filter(|r| r.label == SPEAKER).count() != 1 {
                    return Err("発言者を1つだけ選んでください".into());
                }
                if !has(BASIS) {
                    return Err("根拠の番号を1つ以上付けてください".into());
                }
            }
            SPEAKER => {
                one_of(node.fields.get("type").map(String::as_str).unwrap_or_default(), &SPEAKER_TYPES, "発言者の種別")?;
                if let Some(same) = self.nodes(&mut vec![])?.into_iter().find(|n| n.kind == SPEAKER && n.title == node.title) {
                    return Err(format!("同じ名前の発言者があります: {} {}", same.id, same.title));
                }
            }
            SOURCE => {
                let url = node.fields.get("url");
                let same = self.nodes(&mut vec![])?.into_iter().find(|n| n.kind == SOURCE && n.fields.get("url") == url);
                if let Some(same) = same {
                    return Err(format!("同じURLの情報源があります: {} {}", same.id, same.title));
                }
            }
            _ => {}
        }
        let mut parent = new.parent.as_deref().filter(|p| !p.is_empty()).map(|p| self.node(p)).transpose()?;
        if let Some(home) = home_of(&node.kind) {
            let mut place = parent.take().ok_or(format!("{}を置く{home}を選んでください", node.kind))?;
            // 争点を選ばずにトピックへ置かれた意見は、全体についての争点に入れる
            if home == ISSUE && place.kind == TOPIC {
                place = self.whole_issue(&place.id)?;
                node.id = self.next_id();
            }
            if place.kind != home {
                return Err(format!("{}は{home}の中にだけ置けます", node.kind));
            }
            node.fixed = Some(place.id);
        }
        if node.kind == TOPIC && parent.is_some() {
            return Err("トピックは、ほかのノードの下には置けません".into());
        }
        let path = self.root.join(format!("nodes/{}.md", node.id));
        let mut file = io(OpenOptions::new().write(true).create_new(true).open(&path), &path)?;
        io(file.write_all(render(&node).as_bytes()), &path)?;
        if let Some(mut parent) = parent {
            parent.refs.push(Ref { label: label_for(&parent.kind, &node.kind).into(), to: node.id.clone() });
            self.save(&parent)?;
        }
        Ok(node.id)
    }

    /// 「全体としてどうするか」の争点。無ければ作る
    fn whole_issue(&self, topic: &str) -> Result<Node> {
        let known = self.nodes(&mut vec![])?;
        if let Some(issue) = known.into_iter().find(|n| n.kind == ISSUE && n.title == WHOLE && n.fixed.as_deref() == Some(topic)) {
            return Ok(issue);
        }
        let issue = Node {
            id: self.next_id(), kind: ISSUE.into(), title: WHOLE.into(), fixed: Some(topic.into()),
            fields: [("added".to_string(), today())].into(), ..Default::default()
        };
        self.save(&issue)?;
        Ok(issue)
    }

    /// 意見を、同じトピックの別の争点に移す
    pub fn move_to_issue(&self, ids: &[String], issue: &str) -> Result<()> {
        let _lock = self.lock()?;
        let to = self.node(issue)?;
        if to.kind != ISSUE {
            return Err(format!("{issue} は争点ではありません"));
        }
        let mut nodes = Vec::new();
        for id in ids {
            let node = self.node(id)?;
            if home_of(&node.kind) != Some(ISSUE) {
                return Err(format!("{id} は{}なので、争点には移せません", node.kind));
            }
            let from = self.node(node.fixed.as_deref().unwrap_or_default())?;
            if from.fixed != to.fixed {
                return Err(format!("{id} と {issue} は、別のトピックのものです"));
            }
            nodes.push(node);
        }
        for mut node in nodes {
            node.fixed = Some(to.id.clone());
            self.save(&node)?;
        }
        Ok(())
    }

    /// 種類の分け方が前の形のデータを直す。「立場」と「自分の意見」は「意見」に、「情報」は「根拠」にし、
    /// トピックに直接付いていた意見は、全体についての争点に移す。
    /// 「だれの意見か」と書いてあった名前は、発言者のノードにする。
    /// 直す前のファイルは残す。途中で落ちても、次に開いたときに残りを直す
    fn renew(&mut self) -> Result<()> {
        let nodes = self.nodes(&mut vec![])?;
        let is_topic = |id: &str| nodes.iter().any(|n| n.id == id && n.kind == TOPIC);
        let mut old = Vec::new();
        for node in &nodes {
            let astray = home_of(&node.kind) == Some(ISSUE) && node.fixed.as_deref().is_some_and(is_topic);
            if astray || is_nameless(node) || has_old_kind(&read(&self.path(&node.id)?)?) {
                old.push((node, astray));
            }
        }
        if old.is_empty() {
            return Ok(());
        }
        // ノードの前の形から写したばかりなら、元のファイルが別にある
        let keep = (self.migrated.is_none()).then(|| self.root.join("nodes-before-opinions"));
        if let Some(keep) = &keep {
            io(fs::create_dir_all(keep), keep)?;
        }
        let save_old = |name: &str| -> Result<()> {
            let (from, Some(keep)) = (self.root.join("nodes").join(name), &keep) else { return Ok(()) };
            let to = keep.join(name);
            if from.is_file() && !to.exists() {
                write(&to, &read(&from)?)?;
            }
            Ok(())
        };
        save_old("README.md")?;
        write(&self.root.join("nodes/README.md"), include_str!("../template/nodes.md"))?;
        let mut speakers: BTreeMap<String, String> =
            nodes.iter().filter(|n| n.kind == SPEAKER).map(|n| (n.title.clone(), n.id.clone())).collect();
        for (node, astray) in old {
            save_old(&format!("{}.md", node.id))?;
            let mut node = node.clone();
            if astray {
                node.fixed = Some(self.whole_issue(node.fixed.as_deref().unwrap_or_default())?.id);
            }
            if is_nameless(&node) {
                let name = node.fields.remove("who").unwrap_or_default();
                let id = match speakers.get(&name) {
                    Some(id) => id.clone(),
                    None => {
                        let mut speaker = Node { id: self.next_id(), kind: SPEAKER.into(), title: name.clone(), ..Default::default() };
                        speaker.fields.insert("added".into(), today());
                        if is_organization(&name) {
                            speaker.fields.insert("type".into(), SPEAKER_TYPES[0].into());
                        }
                        self.save(&speaker)?;
                        speakers.insert(name, speaker.id.clone());
                        speaker.id
                    }
                };
                node.refs.insert(0, Ref { label: SPEAKER.into(), to: id });
            }
            self.save(&node)?;
        }
        self.migrated.get_or_insert("kinds");
        Ok(())
    }

    /// 自分の意見は書き直さず、新しい版を足す
    pub fn add_opinion(&self, new: &NewOpinion) -> Result<String> {
        required(&new.view, "考え")?;
        let mut body = section(&new.view);
        for (heading, part) in [("理由", &new.reason), ("迷っていること", &new.doubt), ("前回から変わったこと", &new.change)] {
            let part = section(part);
            if !part.is_empty() {
                body.push_str(&format!("\n\n## {heading}\n\n{part}"));
            }
        }
        let fields = [("who", ME.to_string()), ("date", today()), ("review", new.review.clone())];
        let _lock = self.lock()?;
        self.insert(&NewNode {
            kind: OPINION.into(),
            title: headline(&new.view),
            body,
            fields: fields.into_iter().map(|(k, v)| (k.into(), v)).collect(),
            refs: new.refs.clone(),
            parent: Some(new.issue.clone()),
        })
    }

    pub fn update_node(&self, id: &str, patch: &NodePatch) -> Result<()> {
        let _lock = self.lock()?;
        let mut node = self.node(id)?;
        if is_mine(&node) && (patch.title.is_some() || patch.body.is_some()) {
            return Err("前の意見は書き直さず、新しい版を足してください".into());
        }
        if node.kind == OPINION && patch.fields.contains_key("who") {
            return Err("だれの意見かは書き換えられません。発言者をつなぎ直してください".into());
        }
        if node.kind == SPEAKER && let Some(title) = &patch.title {
            let title = one_line(title);
            if let Some(same) = self.nodes(&mut vec![])?.into_iter().find(|n| n.kind == SPEAKER && n.id != id && n.title == title) {
                return Err(format!("同じ名前の発言者があります: {} {}", same.id, same.title));
            }
        }
        if let Some(title) = &patch.title {
            node.title = one_line(title);
        }
        if let Some(body) = &patch.body {
            if patch.base.as_ref().is_some_and(|b| b.replace("\r\n", "\n").trim() != node.body) {
                return Err("編集中に中身が変わりました。開き直してから編集してください".into());
            }
            node.body = body.clone();
        }
        for (key, value) in &patch.fields {
            if !key.chars().all(|c| c.is_ascii_lowercase()) || is_reserved(key) {
                return Err(format!("使えない項目です: {key}"));
            }
            node.fields.insert(key.clone(), one_line(value));
        }
        match patch.checked {
            Some(true) => drop(node.fields.insert("checked".into(), today())),
            Some(false) => drop(node.fields.remove("checked")),
            None => {}
        }
        node.fields.retain(|_, v| !v.is_empty());
        check(&node)?;
        self.save(&node)
    }

    pub fn link(&self, from: &str, to: &str) -> Result<()> {
        let _lock = self.lock()?;
        let mut node = self.node(from)?;
        let r = self.target(&node, to)?;
        if node.refs.iter().any(|r| r.to == to) {
            return Err("もうつながっています".into());
        }
        // 1つの意見の発言者は1人だけなので、前の発言者と入れ替える
        if r.label == SPEAKER {
            node.refs.retain(|r| r.label != SPEAKER);
        }
        node.refs.push(r);
        self.save(&node)
    }

    /// 参照だけを外す。指されていたノードは残る
    pub fn unlink(&self, from: &str, to: &str) -> Result<()> {
        let _lock = self.lock()?;
        let mut node = self.node(from)?;
        let gone: Vec<Ref> = node.refs.extract_if(.., |r| r.to == to).collect();
        let Some(gone) = gone.first() else { return Err("つながっていません".into()) };
        let needed = matches!((node.kind.as_str(), gone.label.as_str()), (INFO, FROM) | (OPINION, BASIS | SPEAKER)) && !is_mine(&node);
        if needed && !node.refs.iter().any(|r| r.label == gone.label) {
            return Err(format!("{}は1つ以上必要です。先に別のものを加えてください", gone.label));
        }
        self.save(&node)
    }

    /// ノードと、そこに固定されたノードを trash に移し、ほかからの参照を外す。移した番号を返す
    pub fn remove_node(&self, id: &str) -> Result<Vec<String>> {
        let _lock = self.lock()?;
        self.path(id)?;
        let nodes = self.nodes(&mut vec![])?;
        let spoken = nodes.iter().filter(|n| speaker_of(n) == Some(id)).count();
        if spoken > 0 {
            return Err(format!("この発言者の意見が{spoken}件あります。先に別の発言者につなぎ直すか、意見を消してください"));
        }
        // トピックには争点が、争点には意見が固定されている
        let mut gone = vec![id.to_string()];
        let mut at = 0;
        while at < gone.len() {
            gone.extend(nodes.iter().filter(|n| n.fixed.as_ref() == Some(&gone[at])).map(|n| n.id.clone()).collect::<Vec<_>>());
            at += 1;
        }
        for mut node in nodes.into_iter().filter(|n| !gone.contains(&n.id)) {
            let before = node.refs.len();
            node.refs.retain(|r| !gone.contains(&r.to));
            if node.refs.len() != before {
                self.save(&node)?;
            }
        }
        let trash = self.root.join("trash");
        io(fs::create_dir_all(&trash), &trash)?;
        for id in &gone {
            let path = self.path(id)?;
            io(fs::rename(&path, trash.join(format!("{id}.md"))), &path)?;
        }
        Ok(gone)
    }

    pub(crate) fn append_row(&self, relative: &str, pick: impl Fn(&Table) -> bool, row: &str) -> Result<()> {
        let path = self.root.join(relative);
        let text = read(&path)?;
        let table = tables(&text).into_iter().rfind(|t| pick(t)).ok_or(format!("{relative} に表がありません"))?;
        write(&path, &insert_line(&text, table.end, row))
    }

    pub fn attach_image(&self, id: &str, extension: &str, bytes: &[u8]) -> Result<String> {
        let extension = extension.to_lowercase();
        one_of(&extension, &IMAGE_EXTENSIONS, "画像の形式")?;
        let _lock = self.lock()?;
        let mut node = self.node(id)?;
        let dir = self.root.join("screenshots");
        io(fs::create_dir_all(&dir), &dir)?;
        // 前の画像は証拠なので消さず、同じ日の2枚目からは番号を付ける
        let base = format!("{id}_{}", today());
        let name = (1..)
            .map(|n| if n == 1 { format!("{base}.{extension}") } else { format!("{base}_{n}.{extension}") })
            .find(|n| !dir.join(n).exists())
            .unwrap();
        io(fs::write(dir.join(&name), bytes), &dir)?;
        node.fields.insert("screenshot".into(), name.clone());
        self.save(&node)?;
        Ok(name)
    }
}

/// 前書きで別の意味を持つ名前と、アプリだけが書く項目
fn is_reserved(key: &str) -> bool {
    matches!(key, "" | "id" | "kind" | "title" | "fixed" | "refs" | "added" | "checked" | "screenshot")
}

/// 本文の見出しが、区切りの見出しと混ざらないようにする
pub(crate) fn section(text: &str) -> String {
    let text = text.replace("\r\n", "\n");
    text.trim().lines().map(|l| if l.starts_with("## ") { format!("#{l}") } else { l.into() }).collect::<Vec<_>>().join("\n")
}

/// 一覧に出す短い題名
pub(crate) fn headline(text: &str) -> String {
    let text = one_line(text);
    match text.char_indices().nth(60) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text,
    }
}
