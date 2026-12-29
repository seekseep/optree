//! ノードにする前の形(data、topics、sources、opinions の各フォルダ)を読み、nodes に写す。
//! 元のファイルは書き換えない。

use crate::store::*;
use regex::Regex;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

static REF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\b)[DS]\d{2,}(?-u:\b)").unwrap());
static NOTE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)\*\*[^*]*\*\*|[((].*?[))]").unwrap());
/// URLの中の文字は番号とみなさない
static MENTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"https?://[!-'*-~]+|(?-u:\b)[DST]\d{2,}(?-u:\b)").unwrap());

struct Item {
    id: String,
    topic: String,
    kind: String,
    reliability: String,
    source: String,
    date: String,
    url: String,
    retrieved: String,
    /// データフォルダからの相対パス。まだ無ければ None
    screenshot: Option<String>,
    /// 利用者が自分の目で原本を確かめた日
    checked: Option<String>,
    title: String,
    body: String,
}

struct Source {
    id: String,
    name: String,
    url: String,
    provides: String,
    reliability: String,
    category: String,
}

struct Holder {
    name: String,
    stance: String,
    reason: String,
    refs: Vec<String>,
}

/// 意見の木の枝。同じ立場の人や団体をまとめる。
struct Branch {
    stance: String,
    /// false は、発表でまだ確かめていない仮の枠組み
    confirmed: bool,
    holders: Vec<Holder>,
    refs: Vec<String>,
}

struct Topic {
    id: String,
    dir: String,
    title: String,
    priority: String,
    next: String,
    reason: String,
    status: String,
    files: Vec<String>,
    branches: Vec<Branch>,
}

/// 利用者自身の意見。直すときも前の版は消さず、日付ごとに積み重ねる
struct Opinion {
    topic: String,
    file: String,
    date: String,
    next_review: String,
    refs: Vec<String>,
    view: String,
    reason: String,
    doubt: String,
    change: String,
}

struct Old {
    root: PathBuf,
}

fn legacy_id(id: &str, prefix: char) -> bool {
    id.strip_prefix(prefix).is_some_and(|n| n.len() >= 2 && n.chars().all(|c| c.is_ascii_digit()))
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

pub fn is_legacy(root: &Path) -> bool {
    ["data", "sources", "topics"].iter().all(|d| root.join(d).is_dir())
        && ["sources/README.md", "topics/README.md"].iter().all(|f| root.join(f).is_file())
}

/// 前の番号から新しい番号への対応。文書は「T001/numbers.md」のように引く
type Ids = BTreeMap<String, String>;

/// 本文の中のリンクと番号を、新しい番号に直す
fn rewrite(text: &str, topic: Option<&str>, ids: &Ids) -> String {
    let linked = LINK.replace_all(text, |c: &regex::Captures| {
        let (label, href) = (&c[1], &c[2]);
        if href.starts_with("http") {
            return c[0].to_string();
        }
        if let Some(name) = href.strip_prefix("../../screenshots/").or(href.strip_prefix("../screenshots/")) {
            return format!("[{label}](../screenshots/{name})");
        }
        let mut parts = href.rsplit('/').filter(|p| *p != ".");
        let file = parts.next().unwrap_or_default();
        let folder = match parts.next() {
            Some(name) => name.split('-').next().filter(|f| legacy_id(f, 'T')),
            None => topic,
        };
        let key = file.strip_suffix(".md").unwrap_or(file);
        let new = ids.get(key).or_else(|| ids.get(&format!("{}/{file}", folder?)));
        new.map_or_else(|| label.to_string(), |id| format!("[{label}]({id}.md)"))
    });
    MENTION.replace_all(&linked, |c: &regex::Captures| ids.get(&c[0]).cloned().unwrap_or_else(|| c[0].to_string())).into_owned()
}

fn doc_name(file: &str) -> &str {
    match file {
        "positions.md" => "立場のまとめ",
        "facts-and-feelings.md" => "事実と感情",
        "history-and-culture.md" => "歴史と文化",
        "numbers.md" => "数値",
        "foreign-cases.md" => "外国の事例",
        _ => file.trim_end_matches(".md"),
    }
}

fn fields(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs.iter().filter(|(_, v)| !v.trim().is_empty()).map(|(k, v)| (k.to_string(), one_line(v))).collect()
}

fn without_title(text: &str) -> String {
    match text.trim_start().strip_prefix("# ") {
        Some(rest) => rest.split_once('\n').map_or("", |(_, body)| body).trim().into(),
        None => text.trim().into(),
    }
}

/// 読めないファイルが1つでもあれば、欠けたまま写さずに止める
pub fn migrate(root: &Path) -> Result<()> {
    let old = Old { root: root.to_path_buf() };
    let mut problems = Vec::new();
    let (topics, items) = (old.topics(&mut problems)?, old.items(&mut problems)?);
    let (sources, opinions) = (old.sources()?, old.opinions(&mut problems)?);
    if !problems.is_empty() {
        return Err(format!("前の形のデータに読めないファイルがあるので、新しい形に写せません。\n{}", problems.join("\n")));
    }

    let mut ids = Ids::new();
    let mut count = 0;
    let mut take = |key: String| {
        count += 1;
        ids.insert(key, format!("N{count:03}"));
    };
    topics.iter().for_each(|t| take(t.id.clone()));
    sources.iter().for_each(|s| take(s.id.clone()));
    items.iter().for_each(|i| take(i.id.clone()));
    let docs: Vec<(&Topic, &String)> =
        topics.iter().flat_map(|t| t.files.iter().filter(|f| *f != "README.md").map(move |f| (t, f))).collect();
    docs.iter().for_each(|(t, f)| take(format!("{}/{f}", t.id)));
    for topic in &topics {
        ids.insert(format!("{}/README.md", topic.id), ids[&topic.id].clone());
    }
    let link = |label: &str, old: &str| ids.get(old).map(|to| Ref { label: label.into(), to: to.clone() });
    let links = |label: &str, olds: &[String]| -> Vec<Ref> {
        let label_of = |r: &str| if r.starts_with('S') { FROM } else { label }.to_string();
        olds.iter().filter_map(|r| link(&label_of(r), r)).collect()
    };
    let read_doc = |t: &Topic, f: &str| read(&root.join(&t.dir).join(f));

    let mut nodes: Vec<Node> = Vec::new();
    for t in &topics {
        let mine = items.iter().filter(|i| i.topic == t.id).map(|i| i.id.clone());
        let files = docs.iter().filter(|(d, _)| d.id == t.id).map(|(_, f)| format!("{}/{f}", t.id));
        let body = if t.files.iter().any(|f| f == "README.md") { read_doc(t, "README.md")? } else { String::new() };
        nodes.push(Node {
            id: ids[&t.id].clone(), kind: TOPIC.into(), title: t.title.clone(),
            body: rewrite(&without_title(&body), Some(&t.id), &ids),
            refs: links(BRANCH, &mine.chain(files).collect::<Vec<_>>()),
            fields: fields(&[("priority", &t.priority), ("next", &t.next), ("reason", &t.reason), ("status", &t.status)]),
            ..Default::default()
        });
    }
    for s in &sources {
        nodes.push(Node {
            id: ids[&s.id].clone(), kind: SOURCE.into(), title: s.name.clone(),
            fields: fields(&[("url", &s.url), ("provides", &plain(&s.provides)), ("reliability", &s.reliability), ("category", &s.category)]),
            ..Default::default()
        });
    }
    for i in &items {
        let shot = i.screenshot.as_deref().unwrap_or_default().trim_start_matches("screenshots/");
        nodes.push(Node {
            id: ids[&i.id].clone(), kind: INFO.into(), title: i.title.clone(), body: rewrite(&i.body, None, &ids),
            refs: links(FROM, std::slice::from_ref(&i.source)),
            fields: fields(&[
                ("type", &i.kind), ("reliability", &i.reliability), ("date", &i.date), ("url", &i.url), ("retrieved", &i.retrieved),
                ("screenshot", shot), ("checked", i.checked.as_deref().unwrap_or_default()),
            ]),
            ..Default::default()
        });
    }
    for (t, f) in &docs {
        let text = read_doc(t, f)?;
        nodes.push(Node {
            id: ids[&format!("{}/{f}", t.id)].clone(), kind: INFO.into(), title: format!("{}: {}", t.title, doc_name(f)),
            body: rewrite(&without_title(&text), Some(&t.id), &ids),
            refs: links(BASIS, &refs(&text)), fields: fields(&[("type", DIGEST)]), ..Default::default()
        });
    }
    let fixed = |topic: &str| ids.get(topic).cloned();
    for t in &topics {
        for b in &t.branches {
            let mut add = |who: &str, note: &str, reason: &str, status: &str, found: &[String]| {
                count += 1;
                let body = [note, reason].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n\n");
                nodes.push(Node {
                    id: format!("N{count:03}"), kind: OPINION.into(), title: b.stance.clone(), body: rewrite(&body, Some(&t.id), &ids),
                    fixed: fixed(&t.id), refs: links(BASIS, found), fields: fields(&[("who", who), ("status", status)]),
                    ..Default::default()
                });
            };
            if !b.confirmed {
                add("", "", "", "発表で未確認", &b.refs);
            }
            for h in &b.holders {
                add(&h.name, if h.stance == b.stance { "" } else { &h.stance }, &h.reason, "", &h.refs);
            }
        }
    }
    for o in &opinions {
        count += 1;
        let mut body = section(&o.view);
        for (heading, part) in [("理由", &o.reason), ("迷っていること", &o.doubt), ("前回から変わったこと", &o.change)] {
            if !part.is_empty() {
                body.push_str(&format!("\n\n## {heading}\n\n{}", section(part)));
            }
        }
        nodes.push(Node {
            id: format!("N{count:03}"), kind: OPINION.into(), title: headline(&o.view), body: rewrite(&body, Some(&o.topic), &ids),
            fixed: Some(fixed(&o.topic).ok_or(format!("{}: トピックがありません", o.file))?), refs: links(BASIS, &o.refs),
            fields: fields(&[("who", ME), ("date", &o.date), ("review", &o.next_review)]), ..Default::default()
        });
    }

    copy_marks(root, &items, &ids)?;
    // 全部書けてから名前を変えるので、途中で落ちても次に開いたときに最初からやり直せる
    let temp = root.join("nodes.tmp");
    if temp.is_dir() {
        io(fs::remove_dir_all(&temp), &temp)?;
    }
    io(fs::create_dir(&temp), &temp)?;
    write(&temp.join("README.md"), include_str!("../template/nodes.md"))?;
    for node in &nodes {
        write(&temp.join(format!("{}.md", node.id)), &render(node))?;
    }
    io(fs::rename(&temp, root.join("nodes")), &temp)
}

/// ハイライトとスナップショットも、新しい番号の名前で写す
fn copy_marks(root: &Path, items: &[Item], ids: &Ids) -> Result<()> {
    let list = root.join("snapshots/README.md");
    let mut rows = String::new();
    let known = if list.is_file() { read(&list)? } else { String::new() };
    for item in items {
        let (old, new) = (&item.id, &ids[&item.id]);
        let marks = root.join(format!("highlights/{old}.md"));
        if marks.is_file() {
            let text = read(&marks)?
                .replacen(&format!("# {old} "), &format!("# {new} "), 1)
                .replace(&format!("- 魚拓: snapshots/{old}/"), &format!("- スナップショット: snapshots/{new}/"));
            write(&root.join(format!("highlights/{new}.md")), &text)?;
        }
        let from = root.join("snapshots").join(old);
        if !from.is_dir() {
            continue;
        }
        let to = root.join("snapshots").join(new);
        io(fs::create_dir_all(&to), &to)?;
        for entry in io(fs::read_dir(&from), &from)?.filter_map(|e| e.ok()) {
            io(fs::copy(entry.path(), to.join(entry.file_name())), &from)?;
        }
        for row in known.lines().filter(|l| l.starts_with(&format!("| {old} |"))) {
            let row = row.replacen(&format!("| {old} |"), &format!("| {new} |"), 1).replacen(&format!("]({old}/"), &format!("]({new}/"), 1);
            if !known.contains(&row) {
                rows.push_str(&format!("{row}\n"));
            }
        }
    }
    if rows.is_empty() { Ok(()) } else { write(&list, &format!("{}\n{rows}", known.trim_end())) }
}

impl Old {
    fn items(&self, problems: &mut Vec<String>) -> Result<Vec<Item>> {
        let dir = self.root.join("data");
        let mut items = Vec::new();
        for entry in io(fs::read_dir(&dir), &dir)?.filter_map(|e| e.ok()) {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(id) = name.strip_suffix(".md").filter(|id| legacy_id(id, 'D')) else { continue };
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
            for row in table.rows.iter().filter(|r| r.len() >= 5 && legacy_id(&r[0], 'S')) {
                let link = LINK.captures(&row[1]);
                sources.push(Source {
                    id: row[0].clone(),
                    name: link.as_ref().map_or_else(|| row[1].clone(), |c| c[1].to_string()),
                    url: link.map(|c| c[2].to_string()).unwrap_or_default(),
                    provides: row[2].clone(),
                    reliability: row[3].clone(),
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
        if !legacy_id(id, 'T') {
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

    fn opinions(&self, problems: &mut Vec<String>) -> Result<Vec<Opinion>> {
        let dir = self.root.join("opinions");
        let mut opinions = Vec::new();
        let Ok(topics) = fs::read_dir(&dir) else { return Ok(opinions) };
        for folder in topics.filter_map(|e| e.ok()) {
            let topic = folder.file_name().to_string_lossy().into_owned();
            if !legacy_id(&topic, 'T') || !folder.path().is_dir() {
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
}
