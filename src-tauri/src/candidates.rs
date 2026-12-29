//! トピックの候補。Claudeが集め、利用者が選ぶまで candidates.md に置く。
//! 見せる理由に利用者の事情が入ることがあるので、バックアップには送らない。

use crate::store::{Result, Store, one_line, read, required, tables, today, web_url, write};
use serde::{Deserialize, Serialize};

pub const FILE: &str = "candidates.md";
const HEADER: [&str; 9] = ["題名", "何が決まるか", "決める所", "いまの段階", "次の日付", "見せる理由", "はじめに見せる", "元の題名", "出どころ"];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Candidate {
    pub title: String,
    pub decides: String,
    pub place: String,
    pub stage: String,
    pub date: String,
    pub reason: String,
    pub picked: bool,
    pub official: String,
    pub url: String,
}

impl Store {
    pub fn candidates(&self) -> Result<Vec<Candidate>> {
        let path = self.root().join(FILE);
        if !path.exists() {
            return Ok(vec![]);
        }
        let text = read(&path)?;
        let table = tables(&text).into_iter().find(|t| t.header == HEADER).ok_or(format!("{FILE}: 候補の表が読めません"))?;
        Ok(table
            .rows
            .into_iter()
            .map(|mut row| {
                row.resize(HEADER.len(), String::new());
                let [title, decides, place, stage, date, reason, picked, official, url] = row.try_into().unwrap();
                Candidate { title, decides, place, stage, date, reason, picked: picked == "はい", official, url }
            })
            .collect())
    }

    /// 前の候補に足す。同じ題名のものは新しい内容に直し、次の日付が過ぎたものは外す。replace なら前の候補を残さない。
    /// 日付が近い順に並べ、日付の無いものは後に置く。重要だと思う順にはしない
    pub fn add_candidates(&self, new: &[Candidate], replace: bool) -> Result<()> {
        for item in new {
            required(&item.title, "題名")?;
            required(&item.decides, "何が決まるか")?;
            required(&item.place, "決める所")?;
            web_url(&item.url)?;
            if !item.date.is_empty() && chrono::NaiveDate::parse_from_str(&item.date, "%Y-%m-%d").is_err() {
                return Err(format!("次の日付は 2026-01-31 の形で書いてください(「{}」)", item.date));
            }
        }
        let _lock = self.lock()?;
        let mut items = if replace { vec![] } else { self.candidates()? };
        items.retain(|i| !new.iter().any(|n| one_line(&n.title) == i.title) && (i.date.is_empty() || i.date >= today()));
        items.extend_from_slice(new);
        items.sort_by_key(|i| (i.date.is_empty(), i.date.clone()));
        let row = |cells: [&str; 9]| format!("| {} |\n", cells.map(|c| one_line(c).replace('|', "\\|")).join(" | "));
        let mut text = format!("# トピックの候補\n\n{} に更新した。GitHubのバックアップには送らない。\n\n", today());
        text.push_str(&row(HEADER));
        text.push_str(&row(["---"; 9]));
        for i in &items {
            text.push_str(&row([&i.title, &i.decides, &i.place, &i.stage, &i.date, &i.reason, if i.picked { "はい" } else { "" }, &i.official, &i.url]));
        }
        write(&self.root().join(FILE), &text)
    }
}
