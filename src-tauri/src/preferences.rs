//! 利用者の好みとプロフィール。
//! 好みはデータフォルダの CLAUDE.md に1行ずつ書き、Claude Codeが会話の始めに読む。
//! プロフィールは profile.md にだけ書き、トピックの候補を選ぶときに道具で読む。バックアップには送らない。

use crate::store::{Result, Store, io, one_line, read, required, write};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;

const FILE: &str = "CLAUDE.md";
const HEAD: &str = "# 自分の好み\n\noptreeの中のClaudeに、いつも守ってほしい話し方や見せ方。\n\n";

pub const PROFILE: &str = "profile.md";
const PROFILE_HEAD: &str = "# プロフィール\n\nトピックの候補を選ぶためだけに使う。このファイルはGitHubのバックアップに送らない。\n\n";
const PROFILE_ITEMS: [(&str, &str); 5] =
    [("area", "住民票のある場所"), ("age", "年齢"), ("gender", "性別"), ("family", "家族構成"), ("work", "仕事")];

#[derive(Debug, Default, Serialize)]
pub struct Profile {
    pub items: BTreeMap<String, String>,
    /// 利用者がファイルに書き足した行
    pub other: Vec<String>,
}

impl Store {
    pub fn profile(&self) -> Result<String> {
        self.optional(PROFILE)
    }

    /// 画面で直せるように、項目ごとに分ける
    pub fn profile_items(&self) -> Result<Profile> {
        let mut profile = Profile::default();
        for line in self.profile()?.lines().filter_map(|l| l.strip_prefix("- ")) {
            let known = line.split_once(':').and_then(|(name, v)| {
                Some((PROFILE_ITEMS.iter().find(|(_, n)| *n == name.trim())?.0, v.trim()))
            });
            match known {
                Some((key, value)) => drop(profile.items.insert(key.into(), value.into())),
                None => profile.other.push(line.into()),
            }
        }
        Ok(profile)
    }

    /// 渡した項目だけを書き換える。空の項目は消す。利用者が書き足した行は残す
    pub fn set_profile(&self, items: &BTreeMap<String, String>) -> Result<String> {
        if let Some(key) = items.keys().find(|k| !PROFILE_ITEMS.iter().any(|(key, _)| key == k)) {
            return Err(format!("使えない項目です: {key}"));
        }
        let _lock = self.lock()?;
        let mut all = self.profile()?;
        if all.trim().is_empty() {
            all = PROFILE_HEAD.into();
        }
        let mut lines: Vec<String> = all.lines().map(String::from).collect();
        for (key, name) in PROFILE_ITEMS {
            let Some(value) = items.get(key) else { continue };
            let (head, value) = (format!("- {name}: "), one_line(value));
            let at = lines.iter().position(|l| l.starts_with(head.trim_end()));
            match (at, value.is_empty()) {
                (Some(at), true) => drop(lines.remove(at)),
                (Some(at), false) => lines[at] = head + &value,
                (None, true) => {}
                (None, false) => lines.push(head + &value),
            }
        }
        let left = lines.iter().any(|l| l.starts_with("- "));
        let all = if left { lines.join("\n") + "\n" } else { String::new() };
        self.replace(PROFILE, &all)?;
        Ok(all)
    }

    fn optional(&self, name: &str) -> Result<String> {
        let path = self.root().join(name);
        if path.exists() { read(&path) } else { Ok(String::new()) }
    }

    /// 空にするとファイルごと消す
    fn replace(&self, name: &str, text: &str) -> Result<()> {
        let path = self.root().join(name);
        if !text.trim().is_empty() {
            return write(&path, text);
        }
        if path.exists() { io(fs::remove_file(&path), &path) } else { Ok(()) }
    }

    pub fn preferences(&self) -> Result<String> {
        self.optional(FILE)
    }

    /// base は編集を始めたときの中身。その後に変わっていたら上書きしない
    pub fn write_preferences(&self, text: &str, base: &str) -> Result<()> {
        let _lock = self.lock()?;
        if self.preferences()? != base {
            return Err("編集している間に、好みが変わりました。開き直してから、もう一度直してください".into());
        }
        self.replace(FILE, text)
    }

    /// 1行加える。replaces があれば、その行を置き換える。text が空なら消す
    pub fn set_preference(&self, text: &str, replaces: &str) -> Result<String> {
        let _lock = self.lock()?;
        let (text, replaces) = (one_line(text), one_line(replaces));
        let mut all = self.preferences()?;
        if replaces.is_empty() {
            required(&text, "好み")?;
            if all.trim().is_empty() {
                all = HEAD.into();
            }
            if !all.ends_with('\n') {
                all.push('\n');
            }
            all.push_str(&format!("- {text}\n"));
        } else {
            let is_target = |line: &str| line.trim_start().strip_prefix("- ").unwrap_or(line).trim() == replaces;
            let at = all.lines().position(is_target).ok_or(format!("「{replaces}」という好みはありません"))?;
            let mut lines: Vec<String> = all.lines().map(String::from).collect();
            if text.is_empty() {
                lines.remove(at);
            } else {
                lines[at] = format!("- {text}");
            }
            all = lines.join("\n") + "\n";
        }
        self.replace(FILE, &all)?;
        Ok(all)
    }
}
