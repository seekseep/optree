pub mod agent;
pub mod backup;
pub mod browser;
pub mod candidates;
pub mod index;
pub mod legacy;
pub mod marks;
pub mod mcp;
pub mod preferences;
pub mod store;
pub mod tools;

use agent::{Agent, Event};
use index::{Index, Query};
use marks::{Capture, HighlightPatch};
use notify::{RecursiveMode, Watcher};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::Duration;
use store::*;
use tauri::path::BaseDirectory;
use tauri::{AppHandle, Emitter, Manager, State};

struct Workspace {
    store: Store,
    index: Index,
    _watcher: notify::RecommendedWatcher,
}

#[derive(Default)]
struct App {
    workspace: Mutex<Option<Workspace>>,
    agent: Mutex<Option<Agent>>,
    /// 古い接続から遅れて届いたメッセージを画面が見分けるための番号
    generation: AtomicU64,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    root: Option<PathBuf>,
}

impl App {
    fn store(&self) -> Result<Store> {
        let guard = self.workspace.lock().unwrap();
        Ok(guard.as_ref().ok_or("データフォルダを開いていません")?.store.clone())
    }

    fn refresh(&self) -> Result<Snapshot> {
        let mut guard = self.workspace.lock().unwrap();
        let workspace = guard.as_mut().ok_or("データフォルダを開いていません")?;
        let snapshot = workspace.store.snapshot()?;
        workspace.index.rebuild(&snapshot)?;
        Ok(snapshot)
    }
}

fn settings_path(app: &AppHandle) -> Result<PathBuf> {
    Ok(app.path().app_config_dir().map_err(|e| e.to_string())?.join("settings.json"))
}

fn load_settings(app: &AppHandle) -> Settings {
    settings_path(app)
        .ok()
        .and_then(|p| fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save_settings(app: &AppHandle, settings: &Settings) -> Result<()> {
    let path = settings_path(app)?;
    fs::create_dir_all(path.parent().unwrap())
        .and_then(|_| fs::write(&path, serde_json::to_vec_pretty(settings).unwrap()))
        .map_err(|e| format!("設定を保存できません: {e}"))
}

fn bridge_dir(app: &AppHandle) -> Result<PathBuf> {
    let base = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    let dir = base.join("bridge").join(std::process::id().to_string());
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

/// フォルダの変化をまとめて1回だけ伝える
fn watch(dir: &Path, mode: RecursiveMode, changed: impl Fn() + Send + 'static) -> Result<notify::RecommendedWatcher> {
    let (tx, rx) = mpsc::channel::<()>();
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        if let Ok(event) = event
            && !event.kind.is_access()
            && event.paths.iter().any(|p| !p.components().any(|c| c.as_os_str() == ".git"))
        {
            let _ = tx.send(());
        }
    })
    .map_err(|e| e.to_string())?;
    watcher.watch(dir, mode).map_err(|e| format!("フォルダの変化を見張れません: {e}"))?;
    std::thread::spawn(move || {
        while rx.recv().is_ok() {
            while rx.recv_timeout(Duration::from_millis(250)).is_ok() {}
            changed();
        }
    });
    Ok(watcher)
}

fn open_store(app: &AppHandle, state: &App, store: Store) -> Result<Snapshot> {
    let cache = app.path().app_cache_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    // 検索用。いつ消えても作り直す。古い形のファイルや二重起動で開けなければメモリ上に作る
    let index = Index::open(Some(&cache.join("search.sqlite"))).or_else(|_| Index::open(None))?;
    let handle = app.clone();
    let watcher = watch(store.root(), RecursiveMode::Recursive, move || {
        let _ = handle.emit_to("main", "data-changed", ());
    })?;
    app.asset_protocol_scope()
        .allow_directory(store.root().join("screenshots"), false)
        .map_err(|e| e.to_string())?;
    save_settings(app, &Settings { root: Some(store.root().to_path_buf()) })?;
    // 前のフォルダを見ている会話は終わらせる
    state.agent.lock().unwrap().take();
    *state.workspace.lock().unwrap() = Some(Workspace { store, index, _watcher: watcher });
    state.refresh()
}

#[tauri::command(async)]
fn open_last(app: AppHandle, state: State<App>) -> Result<Option<Snapshot>> {
    match load_settings(&app).root {
        Some(root) => open_store(&app, &state, Store::open(&root)?).map(Some),
        None => Ok(None),
    }
}

#[tauri::command(async)]
fn open_folder(app: AppHandle, state: State<App>, path: PathBuf) -> Result<Snapshot> {
    open_store(&app, &state, Store::open(&path)?)
}

#[tauri::command(async)]
fn create_folder(app: AppHandle, state: State<App>, path: PathBuf) -> Result<Snapshot> {
    open_store(&app, &state, Store::create(&path)?)
}

#[tauri::command(async)]
fn restore_folder(app: AppHandle, state: State<App>, repo: String, path: PathBuf) -> Result<Snapshot> {
    backup::restore(&repo, &path)?;
    open_store(&app, &state, Store::open(&path)?)
}

#[tauri::command(async)]
fn refresh(state: State<App>) -> Result<Snapshot> {
    state.refresh()
}

#[tauri::command(async)]
fn search(state: State<App>, query: Query) -> Result<Vec<String>> {
    let guard = state.workspace.lock().unwrap();
    guard.as_ref().ok_or("データフォルダを開いていません")?.index.search(&query)
}

#[tauri::command(async)]
fn add_node(state: State<App>, node: NewNode) -> Result<String> {
    state.store()?.add_node(&node)
}

#[tauri::command(async)]
fn update_node(state: State<App>, id: String, patch: NodePatch) -> Result<()> {
    state.store()?.update_node(&id, &patch)
}

#[tauri::command(async)]
fn remove_node(state: State<App>, id: String) -> Result<Vec<String>> {
    state.store()?.remove_node(&id)
}

#[tauri::command(async)]
fn link_nodes(state: State<App>, from: String, to: String) -> Result<()> {
    state.store()?.link(&from, &to)
}

#[tauri::command(async)]
fn unlink_nodes(state: State<App>, from: String, to: String) -> Result<()> {
    state.store()?.unlink(&from, &to)
}

#[tauri::command(async)]
fn add_opinion(state: State<App>, opinion: NewOpinion) -> Result<String> {
    state.store()?.add_opinion(&opinion)
}

#[tauri::command(async)]
fn attach_image(state: State<App>, id: String, extension: String, bytes: Vec<u8>) -> Result<String> {
    state.store()?.attach_image(&id, &extension, &bytes)
}

#[tauri::command(async)]
fn browser_open(app: AppHandle, url: String, bounds: browser::Bounds) -> Result<()> {
    browser::open(&app, &url, bounds)
}

#[tauri::command(async)]
fn browser_place(app: AppHandle, bounds: Option<browser::Bounds>) -> Result<()> {
    browser::place(&app, bounds)
}

#[tauri::command(async)]
fn browser_step(app: AppHandle, action: String) -> Result<()> {
    browser::step(&app, &action)
}

#[tauri::command(async)]
fn browser_close(app: AppHandle) -> Result<()> {
    browser::close(&app)
}

#[tauri::command(async)]
fn browser_fit(app: AppHandle) -> Result<()> {
    browser::fit(&app)
}

#[tauri::command(async)]
fn browser_paint(app: AppHandle, state: State<App>, item: String) -> Result<Vec<String>> {
    browser::paint(&app, &state.store()?, &item)
}

#[tauri::command(async)]
fn browser_reveal(app: AppHandle, id: String) -> Result<()> {
    browser::reveal(&app, &id)
}

#[tauri::command(async)]
fn capture_save(app: AppHandle, state: State<App>, item: String) -> Result<Capture> {
    browser::capture(&app, &state.store()?, &item)
}

#[tauri::command(async)]
fn capture_open(app: AppHandle, state: State<App>, path: String) -> Result<()> {
    browser::open_capture(&app, &state.store()?, &path)
}

#[tauri::command(async)]
fn add_highlight(app: AppHandle, state: State<App>, item: String, kind: String) -> Result<String> {
    browser::highlight(&app, &state.store()?, &item, &kind)
}

#[tauri::command(async)]
fn update_highlight(state: State<App>, item: String, id: String, patch: HighlightPatch) -> Result<()> {
    state.store()?.update_highlight(&item, &id, &patch)
}

#[tauri::command(async)]
fn remove_highlight(state: State<App>, item: String, id: String) -> Result<()> {
    state.store()?.remove_highlight(&item, &id)
}

#[tauri::command(async)]
fn backup_status(state: State<App>) -> Result<backup::Status> {
    backup::status(state.store()?.root())
}

#[tauri::command(async)]
fn backup_connect(state: State<App>, repo: String) -> Result<()> {
    backup::connect(state.store()?.root(), &repo)
}

#[tauri::command(async)]
fn backup_save(state: State<App>) -> Result<()> {
    backup::save(state.store()?.root())
}

#[tauri::command(async)]
fn preferences(state: State<App>) -> Result<String> {
    state.store()?.preferences()
}

#[tauri::command(async)]
fn write_preferences(state: State<App>, text: String, base: String) -> Result<()> {
    state.store()?.write_preferences(&text, &base)
}

#[tauri::command(async)]
fn profile(state: State<App>) -> Result<String> {
    state.store()?.profile()
}

#[tauri::command(async)]
fn write_profile(state: State<App>, text: String, base: String) -> Result<()> {
    state.store()?.write_profile(&text, &base)
}

#[tauri::command(async)]
fn agent_requirements() -> Vec<agent::Requirement> {
    agent::requirements()
}

/// 接続を始め、会話の番号と、会話に渡すMCPサーバーの起動方法を返す
#[tauri::command(async)]
fn agent_start(app: AppHandle, state: State<App>) -> Result<Value> {
    let store = state.store()?;
    let resource = |path: &str| app.path().resolve(path, BaseDirectory::Resource).map_err(|e| e.to_string());
    let (script, plugin) = (resource("agent/claude-agent-acp.mjs")?, resource("claude/plugin")?);
    let mut guard = state.agent.lock().unwrap();
    guard.take();
    let generation = state.generation.fetch_add(1, Ordering::SeqCst) + 1;
    let handle = app.clone();
    *guard = Some(Agent::start(plain_path(&script).as_ref(), plain_path(store.root()).as_ref(), move |event| {
        let (name, text) = match event {
            Event::Message(line) => ("agent-message", line),
            Event::Exit(error) => ("agent-exit", error),
        };
        let _ = handle.emit_to("main", name, json!({ "generation": generation, "text": text }));
    })?);
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let root = plain_path(store.root());
    Ok(json!({
        "generation": generation,
        "cwd": root,
        "mcp": { "command": plain_path(&exe), "args": ["--mcp", root, bridge_dir(&app)?] },
        "plugin": plain_path(&plugin)
    }))
}

/// Windowsの `\\?\C:\...` という書き方はNode.jsなどが扱えないので、普通の形に戻す
fn plain_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => rest.to_string(),
        _ => text.into_owned(),
    }
}

#[tauri::command(async)]
fn agent_send(state: State<App>, generation: u64, line: String) -> Result<()> {
    if generation != state.generation.load(Ordering::SeqCst) {
        return Err("この会話は終わっています".into());
    }
    state.agent.lock().unwrap().as_mut().ok_or("Claudeにつながっていません")?.send(&line)
}

#[tauri::command(async)]
fn agent_stop(state: State<App>) {
    state.agent.lock().unwrap().take();
}

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(App::default())
        .register_uri_scheme_protocol(browser::CAPTURE_SCHEME, |context, request| {
            browser::serve_capture(context.app_handle().state::<App>().store(), request.uri().path())
        })
        .setup(|app| {
            let bridge = bridge_dir(app.handle())?;
            let (handle, file) = (app.handle().clone(), bridge.join(mcp::UI_FILE));
            let watcher = watch(&bridge, RecursiveMode::NonRecursive, move || {
                // 読んだら消し、同じ画面をもう一度頼まれても気づけるようにする
                if let Some(command) = fs::read(&file).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) {
                    let _ = fs::remove_file(&file);
                    let _ = handle.emit_to("main", "ui-command", command);
                }
            })?;
            app.manage(Mutex::new(watcher));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            open_last, open_folder, create_folder, restore_folder, refresh, search, add_node, update_node,
            remove_node, link_nodes, unlink_nodes, add_opinion, attach_image, browser_open, browser_place,
            browser_step, browser_close, browser_fit, browser_paint, browser_reveal, capture_save, capture_open,
            add_highlight, update_highlight, remove_highlight, backup_status, backup_connect, backup_save, preferences,
            write_preferences, profile, write_profile, agent_requirements, agent_start, agent_send, agent_stop
        ])
        .build(tauri::generate_context!())
        .expect("optreeを起動できません");
    app.run(|app, event| {
        if let tauri::RunEvent::Exit = event {
            app.state::<App>().agent.lock().unwrap().take();
            if let Ok(dir) = bridge_dir(app) {
                let _ = fs::remove_dir_all(dir);
            }
        }
    });
}
