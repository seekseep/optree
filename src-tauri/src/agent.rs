//! ACPアダプターを起動し、1行1メッセージのJSONを画面へ素通しする。
//! 会話の中身は画面側の公式ACPライブラリが扱う。認証はClaude Code自身に任せ、optreeは触らない。

use crate::store::Result;
use crate::tools;
use serde::Serialize;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const MIN_NODE: [u32; 1] = [22];
/// アダプターの package.json の minimumClaudeCodeVersion
const MIN_CLAUDE: [u32; 3] = [2, 1, 327];

pub enum Event {
    Message(String),
    Exit(String),
}

pub struct Agent {
    child: Arc<Mutex<Child>>,
    stdin: Option<ChildStdin>,
}

#[derive(Serialize)]
pub struct Requirement {
    name: &'static str,
    found: Option<String>,
    ok: bool,
    help: &'static str,
}

pub fn requirements() -> Vec<Requirement> {
    let check = |name: &'static str, command: &str, minimum: &[u32], help: &'static str| {
        let found = tools::find(command).and_then(|path| {
            tools::run(tools::command(path).arg("--version"), Duration::from_secs(15)).ok()
        });
        let version = found.as_deref().map(tools::version).unwrap_or_default();
        Requirement { name, ok: found.is_some() && version.as_slice() >= minimum, found: found.map(|f| f.trim().to_string()), help }
    };
    vec![
        check("Claude Code", "claude", &MIN_CLAUDE, "https://code.claude.com/docs/en/setup"),
        check("Node.js", "node", &MIN_NODE, "https://nodejs.org/"),
        check("Git", "git", &[2], "https://git-scm.com/downloads"),
    ]
}

impl Agent {
    pub fn start(script: &Path, cwd: &Path, emit: impl Fn(Event) + Send + Sync + 'static) -> Result<Self> {
        let node = tools::find("node").ok_or("Node.js が見つかりません。バージョン22以上を入れてください")?;
        let claude = tools::find("claude").ok_or("Claude Code が見つかりません。先に入れてログインしてください")?;
        let mut child = tools::command(node)
            .arg(script)
            .current_dir(cwd)
            .env("CLAUDE_CODE_EXECUTABLE", claude)
            // ターミナルのClaude Codeの中から起動しても、入れ子と見なされないようにする
            .env_remove("CLAUDECODE")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Claudeとの接続を始められません: {e}"))?;
        let stdin = child.stdin.take();
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();
        let child = Arc::new(Mutex::new(child));

        let errors = std::thread::spawn(move || {
            let mut tail: Vec<String> = Vec::new();
            for line in BufReader::new(stderr).lines().map_while(|l| l.ok()) {
                tail.push(line);
                if tail.len() > 20 {
                    tail.remove(0);
                }
            }
            tail.join("\n")
        });
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(|l| l.ok()) {
                emit(Event::Message(line));
            }
            emit(Event::Exit(errors.join().unwrap_or_default()));
        });
        Ok(Self { child, stdin })
    }

    pub fn send(&mut self, line: &str) -> Result<()> {
        let stdin = self.stdin.as_mut().ok_or("Claudeとの接続は終わっています")?;
        writeln!(stdin, "{line}").and_then(|_| stdin.flush()).map_err(|e| format!("Claudeへ送れません: {e}"))
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        // 入力を閉じると、アダプターはClaude Codeを片付けて自分で終わる。終わらなければ止める
        self.stdin.take();
        let child = self.child.clone();
        let wait = std::thread::spawn(move || {
            let mut child = child.lock().unwrap();
            for _ in 0..40 {
                if matches!(child.try_wait(), Ok(Some(_))) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            let _ = child.kill();
            let _ = child.wait();
        });
        let _ = wait.join();
    }
}
