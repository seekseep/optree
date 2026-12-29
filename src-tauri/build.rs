fn main() {
    // ここに書いた操作は、capabilitiesで許した画面だけが呼べる。原本のページからは呼べない
    let commands = &[
        "open_last", "open_folder", "create_folder", "restore_folder", "refresh", "search", 
        "add_node", "update_node", "remove_node", "link_nodes", "unlink_nodes", "add_opinion", "attach_image",
        "browser_open", "browser_place", "browser_step", "browser_close", "browser_fit", "browser_paint", "browser_reveal",
        "capture_save", "capture_open", "add_highlight", "update_highlight", "remove_highlight",
        "backup_status", "backup_connect",
        "backup_save", "preferences", "write_preferences", "profile", "write_profile", "agent_requirements", "agent_start", "agent_send", "agent_stop",
    ];
    let manifest = tauri_build::AppManifest::new().commands(commands);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest)).expect("tauri-build");
}
