//! 利用者のPCに入っているコマンド(claude、node、git、gh)を探して動かす。

use crate::store::Result;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

/// Finderから起動したMacのアプリには、ターミナルのPATHが渡らない。
/// ログインシェルに聞き、よくある置き場所も足す。
static SEARCH_PATH: LazyLock<OsString> = LazyLock::new(|| {
    let mut dirs: Vec<PathBuf> = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
    #[cfg(unix)]
    dirs.extend(login_shell_path());
    let home = std::env::home_dir().unwrap_or_default();
    for dir in [".local/bin", ".claude/local", ".volta/bin", ".bun/bin"] {
        dirs.push(home.join(dir));
    }
    if cfg!(windows) {
        if let Some(roaming) = std::env::var_os("APPDATA") {
            dirs.push(PathBuf::from(roaming).join("npm"));
        }
    } else {
        dirs.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    }
    let mut seen = std::collections::HashSet::new();
    dirs.retain(|d| d.is_absolute() && seen.insert(d.clone()));
    std::env::join_paths(dirs).unwrap_or_default()
});

#[cfg(unix)]
fn login_shell_path() -> Vec<PathBuf> {
    const MARK: &str = "__OPTREE_PATH__";
    let shell = std::env::var_os("SHELL").unwrap_or_else(|| "/bin/sh".into());
    let mut command = Command::new(shell);
    command.args(["-ilc", &format!("printf '{MARK}%s{MARK}' \"$(printenv PATH)\"")]);
    let output = run(&mut command, Duration::from_secs(5)).unwrap_or_default();
    let path = output.split(MARK).nth(1).unwrap_or_default().to_string();
    std::env::split_paths(&path).collect()
}

pub fn find(name: &str) -> Option<PathBuf> {
    let names: Vec<String> = if cfg!(windows) {
        ["exe", "cmd"].iter().map(|e| format!("{name}.{e}")).collect()
    } else {
        vec![name.to_string()]
    };
    std::env::split_paths(&*SEARCH_PATH).flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| p.is_file())
}

/// 黒い画面を出さず、探したPATHを渡してコマンドを作る
pub fn command(program: PathBuf) -> Command {
    let mut command = Command::new(program);
    command.env("PATH", &*SEARCH_PATH);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// 終わるまで待って標準出力を返す。時間を過ぎたら止める
pub fn run(command: &mut Command, limit: Duration) -> Result<String> {
    use std::io::Read;
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("コマンドを起動できません: {e}"))?;
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let out = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stdout.read_to_end(&mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    });
    let err = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stderr.read_to_end(&mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    });
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if start.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err("時間内に終わりませんでした".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let (out, err) = (out.join().unwrap_or_default(), err.join().unwrap_or_default());
    if status.success() { Ok(out) } else { Err(if err.trim().is_empty() { out } else { err }.trim().to_string()) }
}

/// "v22.24.0" や "2.1.357 (Claude Code)" から版の数字を取り出す
pub fn version(text: &str) -> Vec<u32> {
    let digits = text.trim_start_matches(|c: char| !c.is_ascii_digit());
    let end = digits.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(digits.len());
    digits[..end].split('.').filter_map(|n| n.parse().ok()).collect()
}
