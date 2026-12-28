//! 検索用のSQLite。正本はmdなので、いつ消しても作り直せる。
//!
//! 日本語は単語の区切りが無く、FTS5標準のtrigramでは「原発」のような2文字の語を引けない。
//! そのため文字を2つずつ(bigram)に切ってから入れ、語句検索で引く。

use crate::store::{Result, Snapshot};
use rusqlite::{Connection, params, params_from_iter};
use serde::Deserialize;
use std::path::Path;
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

pub struct Index {
    db: Connection,
}

fn err(e: rusqlite::Error) -> String {
    format!("検索用データベース: {e}")
}

/// 表記ゆれ(全角と半角、大文字と小文字)をそろえ、文字の続きごとに分ける
fn runs(text: &str) -> Vec<Vec<char>> {
    let normalized: String = text.nfkc().collect::<String>().to_lowercase();
    normalized
        .split(|c: char| !c.is_alphanumeric() && c != 'ー')
        .filter(|r| !r.is_empty())
        .map(|r| r.chars().collect())
        .collect()
}

fn grams(text: &str) -> String {
    let mut out = String::new();
    for run in runs(text) {
        for pair in run.windows(2) {
            out.extend([pair[0], pair[1], ' ']);
        }
        // 最後の1文字も入れて、1文字の検索で漏れないようにする
        out.extend([run[run.len() - 1], ' ']);
        // 別の続きとつながって一致しないように区切る
        out.push_str("\u{1}x ");
    }
    out
}

fn match_expression(text: &str) -> Option<String> {
    let terms: Vec<String> = runs(text)
        .iter()
        .map(|run| match run.len() {
            1 => format!("\"{}\"*", run[0]),
            _ => {
                let pairs: Vec<String> = run.windows(2).map(|p| p.iter().collect()).collect();
                format!("\"{}\"", pairs.join(" "))
            }
        })
        .collect();
    (!terms.is_empty()).then(|| terms.join(" AND "))
}

impl Index {
    /// path が None ならメモリ上に作る
    pub fn open(path: Option<&Path>) -> Result<Self> {
        let db = match path {
            Some(p) => Connection::open(p),
            None => Connection::open_in_memory(),
        }
        .map_err(err)?;
        db.execute_batch(
            "DROP TABLE IF EXISTS docs; DROP TABLE IF EXISTS grams; DROP TABLE IF EXISTS links;
             CREATE TABLE docs(
               rowid INTEGER PRIMARY KEY, id TEXT NOT NULL, kind TEXT NOT NULL, type TEXT NOT NULL, reliability TEXT NOT NULL);
             CREATE TABLE links(a TEXT NOT NULL, b TEXT NOT NULL);
             CREATE INDEX links_a ON links(a); CREATE INDEX links_b ON links(b);
             CREATE VIRTUAL TABLE grams USING fts5(title, body, content='', tokenize='unicode61 remove_diacritics 0');",
        )
        .map_err(err)?;
        Ok(Self { db })
    }

    pub fn rebuild(&mut self, snapshot: &Snapshot) -> Result<()> {
        let tx = self.db.transaction().map_err(err)?;
        tx.execute_batch("DELETE FROM docs; DELETE FROM links; INSERT INTO grams(grams) VALUES('delete-all');").map_err(err)?;
        {
            let mut doc = tx.prepare("INSERT INTO docs VALUES(?1,?2,?3,?4,?5)").map_err(err)?;
            let mut gram = tx.prepare("INSERT INTO grams(rowid,title,body) VALUES(?1,?2,?3)").map_err(err)?;
            let mut link = tx.prepare("INSERT INTO links VALUES(?1,?2)").map_err(err)?;
            for (row, n) in (1i64..).zip(&snapshot.nodes) {
                let get = |key: &str| n.fields.get(key).map(String::as_str).unwrap_or_default();
                doc.execute(params![row, n.id, n.kind, get("type"), get("reliability")]).map_err(err)?;
                let title = format!("{} {} {}", n.id, n.title, get("who"));
                let words = ["next", "reason", "provides", "category", "url", "date"].map(get).join(" ");
                gram.execute(params![row, grams(&title), grams(&format!("{}\n{words}", n.body))]).map_err(err)?;
                for to in n.refs.iter().map(|r| &r.to).chain(&n.fixed) {
                    link.execute(params![n.id, to]).map_err(err)?;
                }
            }
        }
        tx.commit().map_err(err)
    }

    /// 合うノードの番号を、合い方の強い順に返す
    pub fn search(&self, query: &Query) -> Result<Vec<String>> {
        let mut sql = String::from("SELECT docs.id FROM docs");
        let mut wheres: Vec<String> = Vec::new();
        let mut values: Vec<&str> = Vec::new();
        let expression = match_expression(&query.text);
        if let Some(expression) = &expression {
            sql.push_str(" JOIN grams ON grams.rowid = docs.rowid");
            values.push(expression);
            wheres.push("grams MATCH ?".into());
        } else if !query.text.trim().is_empty() {
            return Ok(vec![]);
        }
        for (column, value) in [("kind", &query.kind), ("type", &query.info_type), ("reliability", &query.reliability)] {
            if let Some(value) = value {
                values.push(value);
                wheres.push(format!("docs.{column} = ?"));
            }
        }
        if let Some(near) = &query.near {
            values.extend([near.as_str(), near.as_str()]);
            wheres.push("docs.id IN (SELECT b FROM links WHERE a = ? UNION SELECT a FROM links WHERE b = ?)".into());
        }
        if !wheres.is_empty() {
            sql.push_str(&format!(" WHERE {}", wheres.join(" AND ")));
        }
        sql.push_str(if expression.is_some() { " ORDER BY bm25(grams, 4.0, 1.0)" } else { " ORDER BY docs.rowid" });
        sql.push_str(&format!(" LIMIT {}", query.limit.unwrap_or(1000).min(1000)));
        let mut statement = self.db.prepare(&sql).map_err(err)?;
        let hits = statement.query_map(params_from_iter(values), |r| r.get(0)).map_err(err)?;
        hits.collect::<rusqlite::Result<_>>().map_err(err)
    }
}
