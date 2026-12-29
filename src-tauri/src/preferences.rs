//! 利用者の好み。データフォルダの CLAUDE.md に1行ずつ書き、Claude Codeが会話の始めに読む。

use crate::store::{Result, Store, io, one_line, read, required, write};
use std::fs;

const FILE: &str = "CLAUDE.md";
const HEAD: &str = "# 自分の好み\n\noptreeの中のClaudeに、いつも守ってほしい話し方や見せ方。\n\n";

impl Store {
    pub fn preferences(&self) -> Result<String> {
        let path = self.root().join(FILE);
        if path.exists() { read(&path) } else { Ok(String::new()) }
    }

    /// base は編集を始めたときの中身。その後に変わっていたら上書きしない
    pub fn write_preferences(&self, text: &str, base: &str) -> Result<()> {
        let _lock = self.lock()?;
        if self.preferences()? != base {
            return Err("編集している間に、好みが変わりました。開き直してから、もう一度直してください".into());
        }
        self.save_preferences(text)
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
        self.save_preferences(&all)?;
        Ok(all)
    }

    fn save_preferences(&self, text: &str) -> Result<()> {
        let path = self.root().join(FILE);
        if !text.trim().is_empty() {
            return write(&path, text);
        }
        if path.exists() { io(fs::remove_file(&path), &path) } else { Ok(()) }
    }
}
