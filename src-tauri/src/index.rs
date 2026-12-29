//! 検索。読み込んだノードをそのまま探す。
//! 日本語は単語の区切りが無いので、言葉に分けず、続いた文字がそのまま入っているかで見る。

use crate::store::Snapshot;
use serde::Deserialize;
use std::cmp::Reverse;
use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Query {
    pub text: String,
    pub kind: Option<String>,
    #[serde(rename = "type")]
    pub info_type: Option<String>,
    pub reliability: Option<String>,
    /// このノードと直接つながるものだけにする
    pub near: Option<String>,
    pub limit: Option<u32>,
}

/// 表記ゆれをそろえた1ノード分の言葉
struct Doc {
    id: String,
    kind: String,
    info_type: String,
    reliability: String,
    title: String,
    body: String,
    links: Vec<String>,
}

#[derive(Default)]
pub struct Index {
    docs: Vec<Doc>,
}

/// 表記ゆれ(全角と半角、大文字と小文字)をそろえ、記号や空白は1つの区切りにする
fn normalize(text: &str) -> String {
    let text = text.nfkc().collect::<String>().to_lowercase();
    let runs = text.split(|c: char| !c.is_alphanumeric() && c != 'ー').filter(|r| !r.is_empty());
    runs.collect::<Vec<_>>().join(" ")
}

impl Index {
    pub fn new(snapshot: &Snapshot) -> Self {
        let docs = snapshot.nodes.iter().map(|n| {
            let get = |key: &str| n.fields.get(key).map(String::as_str).unwrap_or_default();
            let words = ["next", "reason", "provides", "category", "url", "date"].map(get).join(" ");
            Doc {
                id: n.id.clone(),
                kind: n.kind.clone(),
                info_type: get("type").into(),
                reliability: get("reliability").into(),
                title: normalize(&format!("{} {} {}", n.id, n.title, get("who"))),
                body: normalize(&format!("{}\n{words}", n.body)),
                links: n.refs.iter().map(|r| &r.to).chain(&n.fixed).cloned().collect(),
            }
        });
        Self { docs: docs.collect() }
    }

    /// すべての言葉を含むノードの番号を、題名に合うもの、本文に何度も出るものの順に返す
    pub fn search(&self, query: &Query) -> Vec<String> {
        let text = normalize(&query.text);
        let terms: Vec<&str> = text.split_whitespace().collect();
        if terms.is_empty() && !query.text.trim().is_empty() {
            return vec![];
        }
        let near = query.near.as_ref().map(|id| (id, self.docs.iter().find(|d| d.id == *id)));
        let is = |want: &Option<String>, value: &str| want.as_ref().is_none_or(|w| w == value);
        let mut hits: Vec<_> = self
            .docs
            .iter()
            .filter(|d| is(&query.kind, &d.kind) && is(&query.info_type, &d.info_type) && is(&query.reliability, &d.reliability))
            .filter(|d| near.is_none_or(|(id, node)| d.links.contains(id) || node.is_some_and(|n| n.links.contains(&d.id))))
            .filter(|d| terms.iter().all(|t| d.title.contains(t) || d.body.contains(t)))
            .map(|d| {
                let titled = terms.iter().filter(|t| d.title.contains(**t)).count();
                let times: usize = terms.iter().map(|t| d.body.matches(t).count()).sum();
                (Reverse((titled, times)), &d.id)
            })
            .collect();
        // 並べ替えは順番を保つので、同じ合い方なら番号順になる
        hits.sort_by_key(|(rank, _)| *rank);
        hits.into_iter().take(query.limit.unwrap_or(1000).min(1000) as usize).map(|(_, id)| id.clone()).collect()
    }
}
