use optree_lib::index::{Index, Query};
use optree_lib::store::*;
use std::fs;

fn sample() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::create(&dir.path().join("木")).unwrap();
    let source = NewSource {
        name: "見本市役所".into(), url: "https://example.com/".into(), provides: "広報".into(),
        reliability: "A".into(), category: "自治体".into(),
    };
    assert_eq!(store.add_source(&source).unwrap(), "S01");
    assert!(store.add_source(&source).unwrap_err().contains("S01"));
    let topic = NewTopic {
        title: "公園の芝生".into(), slug: "park".into(), priority: "高".into(), next: "".into(), reason: "憩いの場".into(),
    };
    assert_eq!(store.add_topic(&topic).unwrap(), "T001");
    (dir, store)
}

fn item(title: &str, body: &str) -> NewItem {
    NewItem {
        topic: "T001".into(), kind: "主張".into(), reliability: "A".into(), source: "S01".into(),
        title: title.into(), body: body.into(), date: "2026-01-02".into(),
        url: "https://example.com/a".into(), note: "".into(),
    }
}

#[test]
fn adds_and_updates_items() {
    let (_dir, store) = sample();
    assert_eq!(store.add_item(&item("芝生 | 賛成", "緑を\"増やす\"")).unwrap(), "D001");
    assert_eq!(store.add_item(&item("砂場", "本文")).unwrap(), "D002");
    store.update_item("D001", &ItemPatch { reliability: Some("B".into()), checked: Some(true), ..Default::default() }).unwrap();
    let snap = store.snapshot().unwrap();
    assert!(snap.problems.is_empty(), "{:?}", snap.problems);
    let first = &snap.items[0];
    assert_eq!((first.title.as_str(), first.reliability.as_str()), ("芝生 | 賛成", "B"));
    assert_eq!(first.checked.as_deref(), Some(today().as_str()));
    let list = store.read_doc("data/README.md").unwrap();
    assert!(list.contains("| D001 | 主張 | B | 2026-01-02 | [芝生 \\| 賛成](D001.md) | S01 |"), "{list}");
    assert!(store.read_doc("sources/README.md").unwrap().contains("使用中: [D001](../data/D001.md)、[D002](../data/D002.md) |"));
    store.update_item("D001", &ItemPatch { checked: Some(false), ..Default::default() }).unwrap();
    assert_eq!(store.snapshot().unwrap().items[0].checked, None);
}

#[test]
fn rejects_bad_input() {
    let (_dir, store) = sample();
    assert!(store.add_item(&NewItem { kind: "噂".into(), ..item("a", "b") }).is_err());
    assert!(store.add_item(&NewItem { url: "javascript:alert(1)".into(), ..item("a", "b") }).is_err());
    assert!(store.add_item(&NewItem { topic: "T999".into(), ..item("a", "b") }).is_err());
    for path in ["../x.md", "/etc/a.md", "data/../../x.md", ".git/a.md", "data/a.txt", "C:\\a.md"] {
        assert!(store.read_doc(path).is_err(), "{path}");
    }
    assert!(Store::create(store.root()).is_err());
}

#[test]
fn attaches_images_without_replacing() {
    let (_dir, store) = sample();
    store.add_item(&item("a", "b")).unwrap();
    let first = store.attach_image("D001", "PNG", b"1").unwrap();
    let second = store.attach_image("D001", "png", b"2").unwrap();
    assert_ne!(first, second);
    assert_eq!(fs::read(store.root().join("screenshots").join(&first)).unwrap(), b"1");
    let doc = store.read_doc("data/D001.md").unwrap();
    assert_eq!(doc.matches("[スクリーンショット](").count(), 1);
    assert_eq!(store.snapshot().unwrap().items[0].screenshot, Some(format!("screenshots/{second}")));
}

#[test]
fn groups_positions_into_branches() {
    let (_dir, store) = sample();
    store.add_item(&item("a", "b")).unwrap();
    let add = |holder: &str, stance: &str| {
        store.add_position(&NewPosition {
            topic: "T001".into(), holder: holder.into(), stance: stance.into(),
            reason: "理由".into(), refs: vec!["D001".into()],
        })
    };
    add("甲会", "賛成").unwrap();
    add("乙会", "反対").unwrap();
    add("丙会", "賛成(2025年)").unwrap();
    let topic = &store.snapshot().unwrap().topics[0];
    let shape: Vec<_> = topic.branches.iter().map(|b| (b.stance.as_str(), b.holders.len())).collect();
    assert_eq!(shape, [("賛成", 2), ("反対", 1)]);
    assert_eq!(topic.branches[0].refs, ["D001"]);
}

#[test]
fn keeps_every_version_of_opinions() {
    let (_dir, store) = sample();
    store.add_item(&item("a", "b")).unwrap();
    let new = |view: &str| NewOpinion {
        topic: "T001".into(), view: view.into(), reason: "一行目\n## 見出し\n二行目".into(), doubt: "".into(),
        change: "".into(), refs: vec!["D001".into()], next_review: "2027-01-31".into(),
    };
    for view in ["最初", "次", "その次"] {
        store.add_opinion(&new(view)).unwrap();
    }
    assert!(store.add_opinion(&NewOpinion { next_review: "来月".into(), ..new("x") }).is_err());
    let snap = store.snapshot().unwrap();
    let views: Vec<_> = snap.opinions.iter().map(|o| o.view.as_str()).collect();
    assert_eq!(views, ["最初", "次", "その次"]);
    assert_eq!(snap.opinions[0].reason, "一行目\n### 見出し\n二行目");
    assert_eq!((snap.opinions[0].refs.len(), snap.opinions[0].next_review.as_str()), (1, "2027-01-31"));
}

#[test]
fn does_not_overwrite_changed_docs() {
    let (_dir, store) = sample();
    let base = store.read_doc("README.md").unwrap();
    store.write_doc("README.md", &base, "新").unwrap();
    assert!(store.write_doc("README.md", &base, "別").is_err());
}

#[test]
fn reads_crlf() {
    let (_dir, store) = sample();
    store.add_item(&item("a", "b")).unwrap();
    let path = store.root().join("data/D001.md");
    fs::write(&path, fs::read_to_string(&path).unwrap().replace('\n', "\r\n")).unwrap();
    let snap = store.snapshot().unwrap();
    assert_eq!((snap.items.len(), snap.problems.len()), (1, 0));
}

#[test]
fn parallel_adds_get_distinct_ids() {
    let (_dir, store) = sample();
    let handles: Vec<_> = (0..12)
        .map(|n| {
            let store = store.clone();
            std::thread::spawn(move || store.add_item(&item(&format!("n{n}"), "b")).unwrap())
        })
        .collect();
    let mut ids: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 12);
    assert_eq!(store.read_doc("data/README.md").unwrap().matches("](D0").count(), 12);
}

#[test]
fn searches_japanese() {
    let (_dir, store) = sample();
    store.add_item(&item("原発の再稼働", "関西電力がデーターを公表。税")).unwrap();
    store.add_item(&item("大阪都構想", "原子力の発電は別の話。ＡＩ")).unwrap();
    let mut index = Index::open(None).unwrap();
    index.rebuild(&store, &store.snapshot().unwrap()).unwrap();
    let find = |text: &str| -> Vec<String> {
        let query = Query { text: text.into(), ..Default::default() };
        index.search(&query).unwrap().into_iter().filter(|h| h.target == "data").map(|h| h.id).collect()
    };
    assert_eq!(find("原発"), ["D001"]);
    assert_eq!(find("税"), ["D001"]);
    assert_eq!(find("データー"), ["D001"]);
    assert_eq!(find("都構想"), ["D002"]);
    assert_eq!(find("ai"), ["D002"]);
    assert_eq!(find("大阪 発電"), ["D002"]);
    assert_eq!(find("D002"), ["D002"]);
    assert!(find("構大").is_empty());
    assert!(find("\" OR *").is_empty());
    let filtered = index.search(&Query { kind: Some("主張".into()), ..Default::default() }).unwrap();
    assert_eq!(filtered.len(), 2);
}

/// 手元の本物のデータで確かめる: OPTREE_REAL=/path cargo test real -- --nocapture
#[test]
fn real_folder() {
    let Ok(path) = std::env::var("OPTREE_REAL") else { return };
    let store = Store::open(path.as_ref()).unwrap();
    let snap = store.snapshot().unwrap();
    println!("{} topics, {} items, {} sources, {:?}", snap.topics.len(), snap.items.len(), snap.sources.len(), snap.problems);
    for t in &snap.topics {
        println!("{} {} {:?}", t.id, t.title, t.branches.iter().map(|b| format!("{}{}:{}", if b.confirmed { "" } else { "?" }, b.stance, b.holders.len())).collect::<Vec<_>>());
    }
    let mut index = Index::open(None).unwrap();
    let start = std::time::Instant::now();
    index.rebuild(&store, &snap).unwrap();
    println!("rebuild {:?}", start.elapsed());
    for q in ["原発", "給付付き税額控除", "税"] {
        println!("{q}: {}", index.search(&Query { text: q.into(), ..Default::default() }).unwrap().len());
    }
}

#[test]
fn keeps_highlights_and_captures() {
    use optree_lib::marks::*;
    let (_dir, store) = sample();
    store.add_item(&item("a", "b")).unwrap();
    let page = |text: &str| Page { html: "<html><body>x</body></html>".into(), text: text.into() };
    let url = "https://example.com/a|b";
    let point = |quote: &str| Point { quote: quote.into(), note: "見込みの数字".into() };
    assert!(store.propose_highlights("D001", "注意", &[point("二")]).unwrap_err().contains("魚拓を残す"));
    let first = store.save_capture("D001", url, &page("予算は\n 1億円。来年も予算は1億円。")).unwrap();
    // 空白だけの違いや、ページ内の位置の違いでは残し直さない
    assert_eq!(store.save_capture("D001", &format!("{url}#top"), &page("予算は1億円。来年も 予算は1億円。")).unwrap(), first);
    let second = store.save_capture("D001", url, &page("予算は2億円。")).unwrap();
    assert_ne!(first.path, second.path);
    assert_eq!(store.captures(), [first.clone(), second.clone()]);
    let html = String::from_utf8(store.capture_html(&first.path).unwrap()).unwrap();
    assert!(html.find("Content-Security-Policy").unwrap() < html.find("<html").unwrap());
    for path in ["snapshots/D001/../../README.html", "snapshots/D001/x.html", "../a.html", "snapshots/D001/2026-12-28.txt"] {
        assert!(store.capture_html(path).is_err(), "{path}");
    }

    let passage = Passage { quote: "予算は\n1億円".into(), before: "。来年も".into(), after: "。".into() };
    assert_eq!(store.add_highlight(&first, "大事", &passage).unwrap(), "H1");
    assert_eq!(store.add_highlight(&first, "注意", &passage).unwrap(), "H1");
    assert!(store.add_highlight(&first, "怪しい", &passage).is_err());
    let note = "一行目\n## 見出し\n> 引用\n- 種類: 大事";
    store.update_highlight("D001", "H1", &HighlightPatch { note: Some(note.into()), ..Default::default() }).unwrap();

    assert!(store.propose_highlights("D001", "注意", &[point("無い文")]).unwrap_err().contains("無い文"));
    assert_eq!(store.propose_highlights("D001", "注意", &[point("予算は 2億円"), point("予算は2億円")]).unwrap(), ["H2"]);
    let all = store.snapshot().unwrap().highlights;
    assert_eq!((all[0].kind.as_str(), all[0].quote.as_str(), all[0].candidate), ("注意", "予算は 1億円", false));
    assert_eq!(all[0].note, note.replace("## ", "### ").replace("####", "###"));
    assert_eq!((all[1].by.as_str(), all[1].candidate, all[1].after.as_str()), ("Claude", true, "。"));
    store.update_highlight("D001", "H2", &HighlightPatch { keep: Some(true), ..Default::default() }).unwrap();
    store.remove_highlight("D001", "H1").unwrap();
    let left = store.snapshot().unwrap().highlights;
    assert_eq!(left.iter().map(|h| (h.id.as_str(), h.candidate)).collect::<Vec<_>>(), [("H2", false)]);

    let (_, text, next) = store.read_original("D001", 0).unwrap();
    assert_eq!((text.as_str(), next), ("予算は2億円。", None));
    // 手で書き換えて読めなくなったファイルは、上書きして消さない
    let path = store.root().join("highlights/D001.md");
    fs::write(&path, fs::read_to_string(&path).unwrap() + "\n## H9\n\n書きかけ\n").unwrap();
    assert!(store.remove_highlight("D001", "H2").is_err());
}
