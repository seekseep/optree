// Windowsの配布版で、余計な黒い画面を出さない
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    if let [flag, root, bridge] = &args[..]
        && flag == "--mcp"
    {
        if let Err(e) = optree_lib::mcp::run(root.as_ref(), bridge.as_ref()) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    optree_lib::run();
}
