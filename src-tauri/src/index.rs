//! 検索用のSQLite。正本はmdなので、いつ消しても作り直せる。
//!
//! 日本語は単語の区切りが無く、FTS5標準のtrigramでは「原発」のような2文字の語を引けない。
//! そのため文字を2つずつ(bigram)に切ってから入れ、語句検索で引く。

use crate::store::{Result, Snapshot, Store};
use rusqlite::{Connection, params, params_from_iter};
use serde::{Deserialize, Serialize};
use std::path::Path;
use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Query {
    pub text: String,
    pub topic: Option<String>,
    pub kind: Option<String>,
    pub reliability: Option<String>,
    pub source: Option<String>,
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Hit {
    /// data / topic / source / opinion
    pub target: String,
    pub id: String,
    /// トピックや意見のファイル。それ以外は空
    pub file: String,
    pub title: String,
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
            "DROP TABLE IF EXISTS docs; DROP TABLE IF EXISTS grams;
             CREATE TABLE docs(
               rowid INTEGER PRIMARY KEY, target TEXT NOT NULL, id TEXT NOT NULL, file TEXT NOT NULL,
               title TEXT NOT NULL, body TEXT NOT NULL, topic TEXT NOT NULL, kind TEXT NOT NULL,
               reliability TEXT NOT NULL, source TEXT NOT NULL, date TEXT NOT NULL);
             CREATE VIRTUAL TABLE grams USING fts5(title, body, content='', tokenize='unicode61 remove_diacritics 0');",
        )
        .map_err(err)?;
        Ok(Self { db })
    }

    pub fn rebuild(&mut self, store: &Store, snapshot: &Snapshot) -> Result<()> {
        let tx = self.db.transaction().map_err(err)?;
        tx.execute_batch("DELETE FROM docs; INSERT INTO grams(grams) VALUES('delete-all');").map_err(err)?;
        {
            let mut doc = tx.prepare("INSERT INTO docs VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)").map_err(err)?;
            let mut gram = tx.prepare("INSERT INTO grams(rowid,title,body) VALUES(?1,?2,?3)").map_err(err)?;
            let mut row = 0i64;
            let mut add = |f: [&str; 10]| -> Result<()> {
                row += 1;
                doc.execute(params![row, f[0], f[1], f[2], f[3], f[4], f[5], f[6], f[7], f[8], f[9]]).map_err(err)?;
                gram.execute(params![row, grams(&format!("{} {}", f[1], f[3])), grams(f[4])]).map_err(err)?;
                Ok(())
            };
            for i in &snapshot.items {
                add(["data", &i.id, "", &i.title, &i.body, &i.topic, &i.kind, &i.reliability, &i.source, &i.date])?;
            }
            for s in &snapshot.sources {
                let body = format!("{} {} {}", s.provides, s.category, s.url);
                add(["source", &s.id, "", &s.name, &body, "", "", &s.reliability, &s.id, ""])?;
            }
            for o in &snapshot.opinions {
                let title = snapshot.topics.iter().find(|t| t.id == o.topic).map_or("", |t| &t.title);
                let body = format!("{}\n{}\n{}\n{}", o.view, o.reason, o.doubt, o.change);
                add(["opinion", &o.topic, &o.file, title, &body, &o.topic, "", "", "", &o.date])?;
            }
            for t in &snapshot.topics {
                for file in &t.files {
                    let body = store.read_doc(&format!("{}/{file}", t.dir)).unwrap_or_default();
                    add(["topic", &t.id, file, &t.title, &body, &t.id, "", "", "", ""])?;
                }
            }
        }
        tx.commit().map_err(err)
    }

    pub fn search(&self, query: &Query) -> Result<Vec<Hit>> {
        let mut sql = String::from("SELECT docs.target, docs.id, docs.file, docs.title FROM docs");
        let mut wheres: Vec<String> = Vec::new();
        let mut values: Vec<String> = Vec::new();
        let expression = match_expression(&query.text);
        if let Some(expression) = &expression {
            sql.push_str(" JOIN grams ON grams.rowid = docs.rowid");
            values.push(expression.clone());
            wheres.push("grams MATCH ?".into());
        } else if !query.text.trim().is_empty() {
            return Ok(vec![]);
        }
        for (column, value) in [
            ("topic", &query.topic),
            ("kind", &query.kind),
            ("reliability", &query.reliability),
            ("source", &query.source),
        ] {
            if let Some(value) = value {
                values.push(value.clone());
                wheres.push(format!("docs.{column} = ?"));
            }
        }
        if !wheres.is_empty() {
            sql.push_str(&format!(" WHERE {}", wheres.join(" AND ")));
        }
        sql.push_str(if expression.is_some() { " ORDER BY bm25(grams, 4.0, 1.0)" } else { " ORDER BY docs.rowid" });
        sql.push_str(&format!(" LIMIT {}", query.limit.unwrap_or(200).min(1000)));
        let mut statement = self.db.prepare(&sql).map_err(err)?;
        let hits = statement
            .query_map(params_from_iter(values), |r| {
                Ok(Hit { target: r.get(0)?, id: r.get(1)?, file: r.get(2)?, title: r.get(3)? })
            })
            .map_err(err)?;
        hits.collect::<rusqlite::Result<_>>().map_err(err)
    }
}
