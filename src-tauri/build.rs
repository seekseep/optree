fn main() {
    // ここに書いた操作は、capabilitiesで許した画面だけが呼べる。原本のページからは呼べない
    let commands = &[
        "open_last", "open_folder", "create_folder", "restore_folder", "refresh", "search", "read_doc", "write_doc",
        "add_item", "update_item", "attach_image", "add_source", "add_topic", "add_position", "add_opinion",
        "browser_open", "browser_place", "browser_step", "browser_close", "browser_fit", "browser_paint", "browser_reveal",
        "capture_save", "capture_open", "add_highlight", "update_highlight", "remove_highlight",
        "backup_status", "backup_connect",
        "backup_save", "agent_requirements", "agent_start", "agent_send", "agent_stop",
    ];
    let manifest = tauri_build::AppManifest::new().commands(commands);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest)).expect("tauri-build");
}
