//! データフォルダを、利用者の非公開GitHubリポジトリへ控える。
//! 政治的な意見を含むので、送る前に毎回、公開リポジトリでないことを確かめる。確かめられなければ送らない。

use crate::store::Result;
use crate::tools;
use serde::Serialize;
use std::path::Path;
use std::time::Duration;

const REMOTE: &str = "optree-backup";
const BRANCH: &str = "optree";
/// 利用者の暮らしの事情が書かれているファイルは送らない
const SENT: [&str; 4] = ["--", ".", ":(exclude)profile.md", ":(exclude)candidates.md"];

#[derive(Serialize)]
pub struct Status {
    /// owner/name。未設定なら None
    pub repo: Option<String>,
    /// まだ控えていない変更の数
    pub changes: usize,
    /// 最後に送った日時
    pub last: Option<String>,
}

fn git(root: &Path, args: &[&str]) -> Result<String> {
    let path = tools::find("git").ok_or("Git が見つかりません")?;
    let mut command = tools::command(path);
    command
        .current_dir(root)
        // 端末でのパスワード入力は待てないので止める(OSの認証画面は出る)
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["-c", "core.autocrlf=false", "-c", "core.quotepath=false"])
        .args(args);
    tools::run(&mut command, Duration::from_secs(180))
}

/// owner/name、https、ssh のどの書き方でも owner/name にそろえる
pub fn parse_repo(input: &str) -> Result<String> {
    let text = input.trim().trim_end_matches('/').trim_end_matches(".git");
    let text = ["https://github.com/", "http://github.com/", "git@github.com:", "ssh://git@github.com/", "github.com/"]
        .iter()
        .find_map(|p| text.strip_prefix(p))
        .unwrap_or(text);
    let valid = |s: &str| {
        !s.is_empty() && !s.starts_with(['.', '-']) && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    };
    match text.split('/').collect::<Vec<_>>()[..] {
        [owner, name] if valid(owner) && valid(name) => Ok(format!("{owner}/{name}")),
        _ => Err("GitHubのリポジトリは「ユーザー名/リポジトリ名」で書いてください".into()),
    }
}

/// ログインせずに見えるなら公開。見えない(404)ときだけ先へ進む
fn ensure_not_public(repo: &str) -> Result<()> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .http_status_as_error(false)
        .tls_config(ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
        .build()
        .into();
    let response = agent
        .get(format!("https://api.github.com/repos/{repo}"))
        .header("User-Agent", "optree")
        .call()
        .map_err(|e| format!("公開か非公開かを確かめられないため、送りませんでした: {e}"))?;
    match response.status().as_u16() {
        404 => Ok(()),
        200 => Err(format!("{repo} は公開リポジトリです。非公開のリポジトリを選んでください")),
        code => Err(format!("公開か非公開かを確かめられないため、送りませんでした(GitHubの応答 {code})")),
    }
}

/// データフォルダ自体がgitの管理対象か。親フォルダのリポジトリには触らない
fn is_repo(root: &Path) -> bool {
    root.join(".git").exists()
}

fn repo(root: &Path) -> Option<String> {
    is_repo(root).then(|| git(root, &["remote", "get-url", REMOTE]).ok()).flatten().and_then(|u| parse_repo(&u).ok())
}

pub fn status(root: &Path) -> Result<Status> {
    if !is_repo(root) {
        return Ok(Status { repo: None, changes: 0, last: None });
    }
    let changed = git(root, &[&["status", "--porcelain", "--untracked-files=all"], &SENT[..]].concat())?.lines().count();
    let tracking = format!("refs/remotes/{REMOTE}/{BRANCH}");
    let waiting = git(root, &["rev-list", "--count", &format!("{tracking}..HEAD")]).ok().and_then(|n| n.trim().parse().ok());
    let last = git(root, &["log", "-1", "--format=%cI", &tracking]).ok().map(|s| s.trim().to_string());
    Ok(Status { repo: repo(root), changes: changed + waiting.unwrap_or(0), last })
}

pub fn connect(root: &Path, input: &str) -> Result<()> {
    let repo = parse_repo(input)?;
    ensure_not_public(&repo)?;
    let url = format!("https://github.com/{repo}.git");
    git(root, &["ls-remote", &url]).map_err(|e| {
        format!("{repo} を開けません。リポジトリがあるか、このPCのGitがGitHubにログインしているかを確かめてください。\n{e}")
    })?;
    if !is_repo(root) {
        git(root, &["init", "-b", BRANCH])?;
    }
    let _ = git(root, &["remote", "remove", REMOTE]);
    git(root, &["remote", "add", REMOTE, &url])?;
    Ok(())
}

fn commit(root: &Path) -> Result<()> {
    git(root, &[&["add", "-A"], &SENT[..]].concat())?;
    if git(root, &["diff", "--cached", "--quiet"]).is_ok() {
        return Ok(());
    }
    let message = format!("optree {}", chrono::Local::now().format("%Y-%m-%d %H:%M"));
    let mut args = vec![];
    if git(root, &["config", "user.email"]).is_err() {
        args.extend(["-c", "user.name=optree", "-c", "user.email=optree@localhost"]);
    }
    args.extend(["commit", "-m", &message]);
    git(root, &args).map(|_| ())
}

/// 手元を記録し、GitHub側の新しい変更を取り込んでから送る
pub fn save(root: &Path) -> Result<()> {
    let repo = repo(root).ok_or("バックアップ先がまだ決まっていません")?;
    ensure_not_public(&repo)?;
    commit(root)?;
    push(root)
}

fn push(root: &Path) -> Result<()> {
    let tracking = format!("{REMOTE}/{BRANCH}");
    if !git(root, &["ls-remote", "--heads", REMOTE, BRANCH])?.trim().is_empty() {
        git(root, &["fetch", REMOTE, BRANCH])?;
        let mut args = vec![];
        if git(root, &["config", "user.email"]).is_err() {
            args.extend(["-c", "user.name=optree", "-c", "user.email=optree@localhost"]);
        }
        args.extend(["merge", "--no-edit", &tracking]);
        if let Err(e) = git(root, &args) {
            let _ = git(root, &["merge", "--abort"]);
            return Err(format!("GitHub側の変更と同じ場所を編集しています。手元は元のままです。\n{e}"));
        }
    }
    git(root, &["push", REMOTE, &format!("HEAD:refs/heads/{BRANCH}")])?;
    let _ = git(root, &["fetch", REMOTE, BRANCH]);
    Ok(())
}

/// 別のPCで、控えからデータフォルダを作る
pub fn restore(input: &str, target: &Path) -> Result<()> {
    let repo = parse_repo(input)?;
    let parent = target.parent().ok_or("置き場所を選んでください")?;
    if target.exists() && std::fs::read_dir(target).is_ok_and(|mut d| d.next().is_some()) {
        return Err("空のフォルダを選んでください".into());
    }
    let url = format!("https://github.com/{repo}.git");
    git(parent, &["clone", "--origin", REMOTE, "--branch", BRANCH, "--", &url, &target.to_string_lossy()])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn reads_repo_names() {
        for text in ["a-b/c.d", "https://github.com/a-b/c.d.git", "git@github.com:a-b/c.d.git", " github.com/a-b/c.d/ "] {
            assert_eq!(parse_repo(text).unwrap(), "a-b/c.d");
        }
        for text in ["", "a", "a/b/c", "--upload-pack=x/y", "https://example.com/a/b"] {
            assert!(parse_repo(text).is_err(), "{text}");
        }
    }

    /// GitHubの代わりに手元の空リポジトリを使い、2台のPCで交互に控える
    #[test]
    fn merges_two_machines() {
        let dir = tempfile::tempdir().unwrap();
        let bare = dir.path().join("remote.git");
        git(dir.path(), &["init", "--bare", "-b", BRANCH, bare.to_str().unwrap()]).unwrap();
        let machine = |name: &str| {
            let root = dir.path().join(name);
            fs::create_dir(&root).unwrap();
            git(&root, &["init", "-b", BRANCH]).unwrap();
            git(&root, &["remote", "add", REMOTE, bare.to_str().unwrap()]).unwrap();
            root
        };
        let save = |root: &Path| commit(root).and_then(|_| push(root));
        let one = machine("one");
        fs::write(one.join("a.md"), "a\n").unwrap();
        save(&one).unwrap();
        fs::write(one.join("profile.md"), "x\n").unwrap();
        fs::write(one.join("candidates.md"), "x\n").unwrap();
        assert_eq!(status(&one).unwrap().changes, 0);
        save(&one).unwrap();
        let two = dir.path().join("two");
        git(dir.path(), &["clone", "--origin", REMOTE, bare.to_str().unwrap(), two.to_str().unwrap()]).unwrap();
        assert!(two.join("a.md").exists() && !two.join("profile.md").exists() && !two.join("candidates.md").exists());
        fs::write(two.join("b.md"), "b\n").unwrap();
        save(&two).unwrap();
        fs::write(one.join("c.md"), "c\n").unwrap();
        assert_eq!(status(&one).unwrap().changes, 1);
        save(&one).unwrap();
        assert!(one.join("b.md").exists());

        fs::write(one.join("a.md"), "one\n").unwrap();
        save(&one).unwrap();
        fs::write(two.join("a.md"), "two\n").unwrap();
        assert!(save(&two).unwrap_err().contains("同じ場所"));
        assert_eq!(fs::read_to_string(two.join("a.md")).unwrap(), "two\n");
    }
}
