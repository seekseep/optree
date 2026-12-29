use optree_lib::index::{Index, Query};
use optree_lib::store::*;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn node(kind: &str, title: &str, fields: &[(&str, &str)], refs: &[&str], parent: &str) -> NewNode {
    NewNode {
        kind: kind.into(), title: title.into(), body: "".into(),
        fields: fields.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<BTreeMap<_, _>>(),
        refs: refs.iter().map(|r| r.to_string()).collect(), parent: Some(parent.into()),
    }
}

/// N001 がトピック、N002 が情報源
fn sample() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::create(&dir.path().join("木")).unwrap();
    assert_eq!(store.add_node(&node(TOPIC, "公園の芝生", &[("priority", "高")], &[], "")).unwrap(), "N001");
    let source = node(SOURCE, "見本市役所", &[("url", "https://example.com/"), ("reliability", "A"), ("category", "自治体")], &[], "");
    assert_eq!(store.add_node(&source).unwrap(), "N002");
    assert!(store.add_node(&source).unwrap_err().contains("N002"));
    (dir, store)
}

fn item(title: &str, body: &str) -> NewNode {
    let fields = [("type", "主張"), ("reliability", "A"), ("date", "2026-01-02"), ("url", "https://example.com/a")];
    NewNode { body: body.into(), ..node(INFO, title, &fields, &["N002"], "N001") }
}

/// 争点の番号を渡す。トピックの番号なら、全体についての争点に入る
fn other(refs: &[&str], topic: &str) -> NewNode {
    node(OPINION, "賛成", &[], refs, topic)
}

fn speaker(name: &str, kind: &str) -> NewNode {
    node(SPEAKER, name, &[("type", kind)], &[], "")
}

fn to(node: &Node) -> Vec<(&str, &str)> {
    node.refs.iter().map(|r| (r.label.as_str(), r.to.as_str())).collect()
}

fn patch(key: &str, value: &str) -> NodePatch {
    NodePatch { fields: [(key.to_string(), value.to_string())].into(), ..Default::default() }
}

#[test]
fn adds_and_updates_nodes() {
    let (_dir, store) = sample();
    assert_eq!(store.add_node(&item("芝生: \"賛成\" \\ #1", "緑を\n\n---\n\n増やす")).unwrap(), "N003");
    store.update_node("N003", &NodePatch { checked: Some(true), ..patch("reliability", "B") }).unwrap();
    let snap = store.snapshot().unwrap();
    assert!(snap.problems.is_empty(), "{:?}", snap.problems);
    let info = &snap.nodes[2];
    assert_eq!((info.title.as_str(), info.body.as_str()), ("芝生: \"賛成\" \\ #1", "緑を\n\n---\n\n増やす"));
    assert_eq!((info.fields["reliability"].as_str(), info.fields["checked"].as_str()), ("B", today().as_str()));
    assert_eq!(to(info), [("出どころ", "N002")]);
    assert_eq!(to(&snap.nodes[0]), [("枝", "N003")]);
    store.update_node("N003", &NodePatch { checked: Some(false), ..Default::default() }).unwrap();
    assert!(!store.node("N003").unwrap().fields.contains_key("checked"));
    let edit = |base: &str| NodePatch { body: Some("新".into()), base: Some(base.into()), ..Default::default() };
    store.update_node("N003", &edit(&info.body)).unwrap();
    assert!(store.update_node("N003", &edit(&info.body)).is_err());
}

#[test]
fn rejects_bad_input() {
    let (_dir, store) = sample();
    let with = |key: &str, value: &str| {
        let mut new = item("a", "b");
        new.fields.insert(key.into(), value.into());
        store.add_node(&new)
    };
    assert!(with("type", "噂").is_err());
    assert!(with("url", "javascript:alert(1)").is_err());
    assert!(with("id", "N009").is_err());
    assert!(with("a: b\nid", "x").is_err());
    assert!(store.add_node(&NewNode { refs: vec![], ..item("a", "b") }).is_err());
    assert!(store.add_node(&NewNode { parent: Some("N999".into()), ..item("a", "b") }).is_err());
    assert!(store.update_node("N001", &patch("screenshot", "../x.png")).is_err());
    for id in ["../README", "N1", "", "N001/../N002"] {
        assert!(store.node(id).is_err(), "{id}");
    }
    assert_eq!(store.snapshot().unwrap().nodes.len(), 2);
    assert!(Store::create(store.root()).is_err());
}

#[test]
fn fixed_nodes_stay_in_one_place() {
    let (_dir, store) = sample();
    store.add_node(&item("a", "b")).unwrap();
    assert_eq!(store.add_node(&speaker("甲会", "組織")).unwrap(), "N004");
    assert!(store.add_node(&other(&["N004"], "N001")).unwrap_err().contains("根拠"));
    assert!(store.add_node(&other(&["N004", "N003"], "N003")).unwrap_err().contains("争点"));
    assert_eq!(store.add_node(&node(ISSUE, "広げるか", &[], &[], "N001")).unwrap(), "N005");
    assert!(store.add_node(&node(ISSUE, "x", &[], &[], "N005")).is_err());
    assert_eq!(store.add_node(&other(&["N004", "N003"], "N005")).unwrap(), "N006");
    let fixed = store.node("N006").unwrap();
    assert_eq!((fixed.fixed.as_deref(), to(&fixed)), (Some("N005"), vec![("発言者", "N004"), ("根拠", "N003")]));
    // 固定のノードは、ほかの場所から参照できない
    assert_eq!(to(&store.node("N001").unwrap()), [("枝", "N003")]);
    assert!(store.link("N001", "N005").is_err());
    assert!(store.link("N001", "N006").is_err());
    assert!(store.unlink("N006", "N003").unwrap_err().contains("1つ以上"));

    // 普通のノードは、いくつの場所からでも参照できる
    store.add_node(&node(TOPIC, "別", &[], &[], "")).unwrap();
    store.link("N007", "N003").unwrap();
    assert!(store.link("N007", "N003").is_err());
    assert!(store.link("N007", "N007").is_err());
    assert!(store.link("N007", "N001").unwrap_err().contains("トピック"));
    assert!(store.add_node(&node(TOPIC, "下", &[], &[], "N001")).is_err());
    store.unlink("N007", "N003").unwrap();
    assert_eq!(store.node("N007").unwrap().refs, []);
}

#[test]
fn removing_moves_to_trash() {
    let (_dir, store) = sample();
    store.add_node(&item("a", "b")).unwrap();
    store.add_node(&speaker("甲会", "組織")).unwrap();
    store.add_node(&other(&["N004", "N003"], "N001")).unwrap();
    assert!(store.remove_node("N004").unwrap_err().contains("1件"));
    assert_eq!(store.remove_node("N001").unwrap(), ["N001", "N005", "N006"]);
    assert!(store.root().join("trash/N006.md").is_file());
    assert_eq!(store.remove_node("N002").unwrap(), ["N002"]);
    assert_eq!(store.node("N003").unwrap().refs, []);
    // 消した番号は使い回さない
    assert_eq!(store.add_node(&node(TOPIC, "新", &[], &[], "")).unwrap(), "N007");
}

#[test]
fn attaches_images_without_replacing() {
    let (_dir, store) = sample();
    store.add_node(&item("a", "b")).unwrap();
    let first = store.attach_image("N003", "PNG", b"1").unwrap();
    let second = store.attach_image("N003", "png", b"2").unwrap();
    assert_ne!(first, second);
    assert_eq!(fs::read(store.root().join("screenshots").join(&first)).unwrap(), b"1");
    assert_eq!(store.node("N003").unwrap().image, Some(format!("screenshots/{second}")));
}

#[test]
fn keeps_every_version_of_opinions() {
    let (_dir, store) = sample();
    store.add_node(&item("a", "b")).unwrap();
    let new = |view: &str| NewOpinion {
        issue: "N001".into(), view: view.into(), reason: "一行目\n## 見出し\n二行目".into(),
        refs: vec!["N003".into()], review: "2027-01-31".into(), ..Default::default()
    };
    for view in ["最初", "次"] {
        store.add_opinion(&new(view)).unwrap();
    }
    assert!(store.add_opinion(&NewOpinion { review: "来月".into(), ..new("x") }).is_err());
    let opinion = store.node("N005").unwrap();
    assert_eq!((opinion.title.as_str(), opinion.fields["review"].as_str()), ("最初", "2027-01-31"));
    assert_eq!(opinion.body, "最初\n\n## 理由\n\n一行目\n### 見出し\n二行目");
    assert!(store.update_node("N005", &NodePatch { body: Some("変更".into()), ..Default::default() }).is_err());
    store.update_node("N005", &patch("review", "2027-02-01")).unwrap();
    // 争点を選ばなければ、全体についての争点に入る。2つ目は作らない
    let whole = store.node("N004").unwrap();
    assert_eq!((whole.kind.as_str(), whole.title.as_str(), whole.fixed.as_deref()), (ISSUE, WHOLE, Some("N001")));
    assert_eq!(store.node("N006").unwrap().fixed.as_deref(), Some("N004"));
    // だれの意見かで見分け、入れ替えられない
    assert!(is_mine(&opinion));
    store.add_node(&speaker("甲会", "組織")).unwrap();
    assert!(store.link("N005", "N007").is_err());
    assert!(store.update_node("N005", &patch("who", "甲会")).is_err());
}

#[test]
fn opinions_share_speakers() {
    let (_dir, store) = sample();
    store.add_node(&item("a", "b")).unwrap();
    assert!(store.add_node(&speaker("甲会", "党")).is_err());
    assert!(store.add_node(&speaker("自分", "人")).is_err());
    for (name, kind) in [("甲会", "組織"), ("見本 花子", "人")] {
        store.add_node(&speaker(name, kind)).unwrap();
    }
    assert!(store.add_node(&speaker("甲会", "組織")).unwrap_err().contains("N004"));
    assert!(store.update_node("N005", &NodePatch { title: Some("甲会".into()), ..Default::default() }).is_err());
    assert!(store.add_node(&other(&["N003"], "N001")).unwrap_err().contains("発言者"));
    assert!(store.add_node(&other(&["N003", "N004", "N005"], "N001")).unwrap_err().contains("1つだけ"));
    assert!(store.add_node(&node(OPINION, "賛成", &[("who", "甲会")], &["N003", "N004"], "N001")).is_err());
    assert!(store.link("N001", "N004").is_err());

    // 同じ発言者が、いくつもの争点に答えられる
    store.add_node(&node(ISSUE, "広げるか", &[], &[], "N001")).unwrap();
    store.add_node(&other(&["N004", "N003"], "N006")).unwrap();
    store.add_node(&other(&["N004", "N003"], "N001")).unwrap();
    let who = || store.snapshot().unwrap().nodes.iter().filter_map(|n| n.fields.get("who").cloned()).collect::<Vec<_>>();
    assert_eq!(who(), ["甲会", "甲会"]);
    // 名前はファイルに写さないので、直せばすべての意見に反映される
    assert!(!fs::read_to_string(store.root().join("nodes/N007.md")).unwrap().contains("who"));
    store.update_node("N004", &NodePatch { title: Some("新しい甲会".into()), ..Default::default() }).unwrap();
    assert_eq!(who(), ["新しい甲会", "新しい甲会"]);
    assert!(store.unlink("N007", "N004").is_err());
    store.link("N007", "N005").unwrap();
    assert_eq!(to(&store.node("N007").unwrap()), [("根拠", "N003"), ("発言者", "N005")]);
}

#[test]
fn reads_hand_written_files() {
    let (_dir, store) = sample();
    let put = |id: &str, text: &str| fs::write(store.root().join(format!("nodes/{id}.md")), text).unwrap();
    put("N003", "---\r\nid: N003\r\nkind: 情報\r\ntitle: 手書き\r\nmemo: 残す\r\nrefs:\r\n  出どころ:\r\n    - N002\r\n  枝: [N001, N099]\r\n---\r\n本文\r\n");
    put("N004", "---\nid: N004\nkind: 情報\ntitle: x\n意味のない行\n---\n");
    let snap = store.snapshot().unwrap();
    assert_eq!(snap.nodes.len(), 3);
    assert_eq!((snap.nodes[2].fields["memo"].as_str(), snap.nodes[2].body.as_str()), ("残す", "本文"));
    assert_eq!(to(&snap.nodes[2]), [("出どころ", "N002"), ("枝", "N001"), ("枝", "N099")]);
    assert_eq!(snap.problems.len(), 2, "{:?}", snap.problems);
}

#[test]
fn parallel_adds_lose_nothing() {
    let (_dir, store) = sample();
    let handles: Vec<_> = (0..12)
        .map(|n| {
            let store = store.clone();
            std::thread::spawn(move || store.add_node(&item(&format!("n{n}"), "b")).unwrap())
        })
        .collect();
    let mut ids: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!((ids.len(), store.node("N001").unwrap().refs.len()), (12, 12));
}

#[test]
fn searches_japanese() {
    let (_dir, store) = sample();
    store.add_node(&item("原発の再稼働", "関西電力がデーターを公表。税")).unwrap();
    store.add_node(&item("大阪都構想", "原子力の発電は別の話。ＡＩ")).unwrap();
    let mut index = Index::open(None).unwrap();
    index.rebuild(&store.snapshot().unwrap()).unwrap();
    let find = |text: &str| index.search(&Query { text: text.into(), kind: Some(INFO.into()), ..Default::default() }).unwrap();
    assert_eq!(find("原発"), ["N003"]);
    assert_eq!(find("税"), ["N003"]);
    assert_eq!(find("データー"), ["N003"]);
    assert_eq!(find("都構想"), ["N004"]);
    assert_eq!(find("ai"), ["N004"]);
    assert_eq!(find("大阪 発電"), ["N004"]);
    assert_eq!(find("N004"), ["N004"]);
    assert!(find("構大").is_empty());
    assert!(find("\" OR *").is_empty());
    let near = index.search(&Query { near: Some("N002".into()), info_type: Some("主張".into()), ..Default::default() }).unwrap();
    assert_eq!(near, ["N003", "N004"]);
}

/// ノードにする前の形のフォルダ
fn old_folder(root: &Path) {
    let put = |path: &str, text: &str| {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    put("README.md", "# 利用者が書いた説明\n");
    put("sources/README.md", "# 情報源\n\n## 自治体\n\n| ID | 情報源 | 取れる情報 | 信頼度 | 状態 |\n|---|---|---|---|---|\n| S01 | [見本市](https://example.com/S01) | 広報 | A | 未使用 |\n");
    put("topics/README.md", "# トピック\n\n| 優先度 | 番号 | トピック | 次の動き | 関わる理由 | 状態 |\n|---|---|---|---|---|---|\n| 高 | T001 | [芝生](./T001-park/README.md) | 2月 | 近い | 整理中 |\n");
    put("topics/T001-park/README.md", "# 芝生\n\nD001と[D001](../../data/D001.md)、[立場](positions.md)、[一覧](../../sources/README.md)、https://example.com/D001\n");
    put("topics/T001-park/positions.md", "# 立場\n\n| 立場 | 考え方 | 主な理由 | データ |\n|---|---|---|---|\n| 甲会 | 賛成 | 緑 | [D001](../../data/D001.md) |\n");
    put("data/README.md", "# データ\n\n| ID | 区別 | 信頼度 | 日付 | 題名 | 情報源 |\n|---|---|---|---|---|---|\n| D001 | 主張 | A | 2026-01-02 | [緑](D001.md) | S01 |\n");
    put("data/D001.md", "---\nid: D001\ntopic: T001\nkind: 主張\nreliability: A\nsource: S01\ntitle: 緑\ndate: 2026-01-02\nurl: https://example.com/a\nretrieved: 2026-01-03\n---\n\n# 緑\n\n本文\n");
    put("snapshots/README.md", "# 魚拓\n\n| 情報 | 魚拓 | URL |\n|---|---|---|\n| D001 | [2026-01-03](D001/2026-01-03.html) | https://example.com/a |\n");
    put("snapshots/D001/2026-01-03.html", "<html></html>");
    put("highlights/D001.md", "# D001 緑\n\n## H01\n\n- 種類: 大事\n- 付けた人: 自分\n- 状態: 残す\n- 日付: 2026-01-03\n- URL: https://example.com/a\n- 魚拓: snapshots/D001/2026-01-03.html\n- 前: \n- 後: \n\n> 緑\n");
    put("opinions/T001/2026-01-04.md", "---\ndate: 2026-01-04\nnext_review: 2026-02-04\nrefs: [D001]\n---\n\n## 考え\n\nよい\n\n## 理由\n\nD001のため\n");
}

#[test]
fn moves_old_folders_to_nodes() {
    let dir = tempfile::tempdir().unwrap();
    old_folder(dir.path());
    let before = fs::read(dir.path().join("topics/T001-park/README.md")).unwrap();
    let store = Store::open(dir.path()).unwrap();
    let snap = store.snapshot().unwrap();
    assert!(snap.problems.is_empty(), "{:?}", snap.problems);
    let kinds: Vec<_> = snap.nodes.iter().map(|n| n.kind.as_str()).collect();
    assert_eq!(kinds, [TOPIC, SOURCE, INFO, INFO, OPINION, OPINION, ISSUE, SPEAKER]);
    assert!(is_mine(&snap.nodes[5]));
    assert_eq!((snap.migrated, snap.nodes[6].fixed.as_deref()), (Some("folder"), Some("N001")));
    assert!(!dir.path().join("nodes-before-opinions").exists());
    assert_eq!(snap.nodes[5].body, "よい\n\n## 理由\n\nN003のため");
    assert_eq!(snap.nodes[0].body, "N003と[N003](N003.md)、[立場](N004.md)、一覧、https://example.com/D001");
    assert_eq!(to(&snap.nodes[0]), [("枝", "N003"), ("枝", "N004")]);
    assert_eq!((snap.nodes[4].fields["who"].as_str(), snap.nodes[4].fixed.as_deref()), ("甲会", Some("N007")));
    assert_eq!(snap.nodes[1].fields["url"], "https://example.com/S01");
    assert!(dir.path().join("snapshots/N003/2026-01-03.html").is_file());
    assert_eq!(snap.highlights[0].capture, "snapshots/N003/2026-01-03.html");
    let path = dir.path().join("highlights/N003.md");
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("- スナップショット: snapshots/N003/"));
    // 「魚拓」と書いた前の版のファイルも読める
    fs::write(&path, text.replace("- スナップショット:", "- 魚拓:")).unwrap();
    assert_eq!(store.snapshot().unwrap().highlights, snap.highlights);
    assert_eq!(fs::read(dir.path().join("topics/T001-park/README.md")).unwrap(), before);
    assert_eq!(fs::read_to_string(dir.path().join("README.md")).unwrap(), "# 利用者が書いた説明\n");
    // 2回目に開いても写し直さない
    store.update_node("N001", &NodePatch { title: Some("新しい題".into()), ..Default::default() }).unwrap();
    assert_eq!(Store::open(dir.path()).unwrap().node("N001").unwrap().title, "新しい題");
}

#[test]
fn stops_when_old_files_are_broken() {
    let dir = tempfile::tempdir().unwrap();
    old_folder(dir.path());
    fs::write(dir.path().join("data/D001.md"), "前書きの無いファイル").unwrap();
    assert!(Store::open(dir.path()).unwrap_err().contains("D001"));
    assert!(!dir.path().join("nodes").exists());
}

/// 手元の本物のデータの写しで確かめる: OPTREE_REAL=/path cargo test real -- --nocapture
#[test]
fn real_folder() {
    let Ok(path) = std::env::var("OPTREE_REAL") else { return };
    let start = std::time::Instant::now();
    let store = Store::open(path.as_ref()).unwrap();
    println!("open {:?}", start.elapsed());
    let snap = store.snapshot().unwrap();
    for kind in KINDS {
        println!("{kind}: {}", snap.nodes.iter().filter(|n| n.kind == kind).count());
    }
    println!("problems: {:#?}", snap.problems);
    let mut index = Index::open(None).unwrap();
    let start = std::time::Instant::now();
    index.rebuild(&snap).unwrap();
    println!("rebuild {:?}", start.elapsed());
    for q in ["原発", "給付付き税額控除", "税"] {
        println!("{q}: {}", index.search(&Query { text: q.into(), ..Default::default() }).unwrap().len());
    }
}

#[test]
fn keeps_highlights_and_captures() {
    use optree_lib::marks::*;
    let (_dir, store) = sample();
    store.add_node(&item("a", "b")).unwrap();
    let page = |text: &str| Page { html: "<html><body>x</body></html>".into(), text: text.into() };
    let url = "https://example.com/a|b";
    let point = |quote: &str| Point { quote: quote.into(), note: "見込みの数字".into() };
    assert!(store.propose_highlights("N003", "注意", &[point("二")]).unwrap_err().contains("スナップショットを残す"));
    let first = store.save_capture("N003", url, &page("予算は\n 1億円。来年も予算は1億円。")).unwrap();
    // 空白だけの違いや、ページ内の位置の違いでは残し直さない
    assert_eq!(store.save_capture("N003", &format!("{url}#top"), &page("予算は1億円。来年も 予算は1億円。")).unwrap(), first);
    let second = store.save_capture("N003", url, &page("予算は2億円。")).unwrap();
    assert_ne!(first.path, second.path);
    assert_eq!(store.captures(), [first.clone(), second.clone()]);
    let html = String::from_utf8(store.capture_html(&first.path).unwrap()).unwrap();
    assert!(html.find("Content-Security-Policy").unwrap() < html.find("<html").unwrap());
    for path in ["snapshots/N003/../../README.html", "snapshots/N003/x.html", "../a.html", "snapshots/N003/2026-12-28.txt"] {
        assert!(store.capture_html(path).is_err(), "{path}");
    }

    let passage = Passage { quote: "予算は\n1億円".into(), before: "。来年も".into(), after: "。".into() };
    assert_eq!(store.add_highlight(&first, "大事", &passage).unwrap(), "H1");
    assert_eq!(store.add_highlight(&first, "注意", &passage).unwrap(), "H1");
    assert!(store.add_highlight(&first, "怪しい", &passage).is_err());
    let note = "一行目\n## 見出し\n> 引用\n- 種類: 大事";
    store.update_highlight("N003", "H1", &HighlightPatch { note: Some(note.into()), ..Default::default() }).unwrap();

    assert!(store.propose_highlights("N003", "注意", &[point("無い文")]).unwrap_err().contains("無い文"));
    assert_eq!(store.propose_highlights("N003", "注意", &[point("予算は 2億円"), point("予算は2億円")]).unwrap(), ["H2"]);
    let all = store.snapshot().unwrap().highlights;
    assert_eq!((all[0].kind.as_str(), all[0].quote.as_str(), all[0].candidate), ("注意", "予算は 1億円", false));
    assert_eq!(all[0].note, note.replace("## ", "### ").replace("####", "###"));
    assert_eq!((all[1].by.as_str(), all[1].candidate, all[1].after.as_str()), ("Claude", true, "。"));
    store.update_highlight("N003", "H2", &HighlightPatch { keep: Some(true), ..Default::default() }).unwrap();
    store.remove_highlight("N003", "H1").unwrap();
    let left = store.snapshot().unwrap().highlights;
    assert_eq!(left.iter().map(|h| (h.id.as_str(), h.candidate)).collect::<Vec<_>>(), [("H2", false)]);

    let (_, text, next) = store.read_original("N003", 0).unwrap();
    assert_eq!((text.as_str(), next), ("予算は2億円。", None));
    // 手で書き換えて読めなくなったファイルは、上書きして消さない
    let path = store.root().join("highlights/N003.md");
    fs::write(&path, fs::read_to_string(&path).unwrap() + "\n## H9\n\n書きかけ\n").unwrap();
    assert!(store.remove_highlight("N003", "H2").is_err());
}

#[test]
fn keeps_preferences() {
    let (_dir, store) = sample();
    assert_eq!(store.preferences().unwrap(), "");
    store.set_preference("短く\n話す", "").unwrap();
    let text = store.set_preference("数字には年を添える", "").unwrap();
    assert!(text.starts_with("# 自分の好み\n") && text.ends_with("\n\n- 短く 話す\n- 数字には年を添える\n"), "{text}");
    assert!(store.set_preference("", "").is_err());
    assert!(store.set_preference("x", "無い行").is_err());
    assert!(store.set_preference("詳しく話す", "短く 話す").unwrap().contains("- 詳しく話す\n- 数字"));
    assert!(!store.set_preference("", "詳しく話す").unwrap().contains("詳しく"));
    let base = store.preferences().unwrap();
    assert!(store.write_preferences("a", "古い").is_err());
    store.write_preferences("", &base).unwrap();
    assert!(!store.root().join("CLAUDE.md").exists());
}

#[test]
fn renews_old_kinds() {
    let (_dir, store) = sample();
    store.add_node(&item("a", "b")).unwrap();
    // 争点が無かったころのファイル
    let old = "---\nid: N004\nkind: 立場\ntitle: 賛成\nfixed: N001\nwho: 甲会\nrefs:\n  根拠: [N003]\n---\n\n緑\n";
    fs::write(store.root().join("nodes/N004.md"), old).unwrap();
    fs::write(store.root().join("nodes/N005.md"), old.replace("N004", "N005").replace("立場", "自分の意見").replace("who: 甲会\n", "")).unwrap();
    let info = fs::read_to_string(store.root().join("nodes/N003.md")).unwrap().replace("kind: 根拠", "kind: 情報");
    fs::write(store.root().join("nodes/N003.md"), info).unwrap();
    let store = Store::open(store.root()).unwrap();
    let snap = store.snapshot().unwrap();
    assert!(snap.problems.is_empty(), "{:?}", snap.problems);
    assert_eq!((snap.migrated, snap.nodes[5].title.as_str(), snap.nodes.len()), (Some("kinds"), WHOLE, 7));
    assert_eq!(["N003", "N004", "N005"].map(|id| store.node(id).unwrap().kind), [INFO, OPINION, OPINION]);
    assert_eq!((is_mine(&snap.nodes[3]), is_mine(&snap.nodes[4])), (false, true));
    assert!(fs::read_to_string(store.root().join("nodes/N005.md")).unwrap().contains("kind: 意見\ntitle: 賛成\nfixed: N006\nwho: 自分\n"));
    let speaker = &snap.nodes[6];
    assert_eq!((speaker.title.as_str(), speaker.fields["type"].as_str(), snap.nodes[3].fields["who"].as_str()), ("甲会", "組織", "甲会"));
    assert_eq!(to(&store.node("N004").unwrap()), [("発言者", "N007"), ("根拠", "N003")]);
    for id in ["N004", "N005"] {
        assert_eq!(store.node(id).unwrap().fixed.as_deref(), Some("N006"));
    }
    assert_eq!(fs::read_to_string(store.root().join("nodes-before-opinions/N004.md")).unwrap(), old);
    assert_eq!(Store::open(store.root()).unwrap().snapshot().unwrap().migrated, None);

    assert_eq!(store.add_node(&node(ISSUE, "広げるか", &[], &["N003"], "N001")).unwrap(), "N008");
    store.move_to_issue(&["N004".into()], "N008").unwrap();
    assert_eq!(store.node("N004").unwrap().fixed.as_deref(), Some("N008"));
    assert!(store.move_to_issue(&["N003".into()], "N008").is_err());
    assert!(store.move_to_issue(&["N004".into()], "N001").is_err());
    store.add_node(&node(TOPIC, "別", &[], &[], "")).unwrap();
    store.add_node(&node(ISSUE, "x", &[], &[], "N009")).unwrap();
    assert!(store.move_to_issue(&["N004".into()], "N010").unwrap_err().contains("別のトピック"));
}

#[test]
fn keeps_profile_and_candidates_apart() {
    use optree_lib::candidates::Candidate;
    let (_dir, store) = sample();
    let items = |pairs: &[(&str, &str)]| pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    store.set_profile(&items(&[("area", "見本市"), ("age", "30代")])).unwrap();
    let text = store.set_profile(&items(&[("age", ""), ("work", "会社\n勤め")])).unwrap();
    assert!(text.ends_with("\n\n- 投票できる所: 見本市\n- 仕事: 会社 勤め\n"), "{text}");
    assert!(store.set_profile(&items(&[("party", "x")])).is_err());
    assert!(store.write_profile("x", "古い").is_err());
    let snap = store.snapshot().unwrap();
    assert!(snap.profile && !serde_json::to_string(&snap).unwrap().contains("勤め"));
    store.set_profile(&items(&[("area", ""), ("work", "")])).unwrap();
    assert!(!store.root().join("profile.md").exists());

    let item = |title: &str, date: &str| Candidate {
        title: title.into(), date: date.into(), decides: "a|b\\".into(), place: "国".into(), url: "https://example.com/".into(), picked: true, ..Default::default()
    };
    assert!(store.set_candidates(&[item("x", "来月")]).is_err());
    let [none, late, soon] = [item("無い", ""), item("後", "2027-02-01"), item("先", "2027-01-31")];
    store.set_candidates(&[none.clone(), late.clone(), soon.clone()]).unwrap();
    assert_eq!(store.snapshot().unwrap().candidates, [soon, late, none]);
}
