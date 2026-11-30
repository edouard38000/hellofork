//! HelloFork's desktop shell. It owns the window and the app-data folder and has no logic of its own: the
//! front end's tauri transport (`src/adapters/transport/tauri.ts`) sends every call as
//! `core_call { method, args }`, and the shell hands it to [`Core::call`] unchanged. A new core API method
//! (a new line in `crates/hellofork-core/src/api/methods.rs`) is reachable at once, with no change here.

use std::path::PathBuf;

use hellofork_core::{Core, CoreConfig, CoreError};
use serde_json::Value;
use tauri::{Manager, State};

/// The core's data folder, as the front end needs it to load data-folder files (`Transport.fileUrl`).
struct DataDir(PathBuf);

/// The one bridge to the core: a core API method by name (`"menu.getPlan"`) with its JSON arguments
/// (`null` for none). Errors reach the front end as the core's `{ code, message }`.
#[tauri::command]
async fn core_call(core: State<'_, Core>, method: String, args: Value) -> Result<Value, CoreError> {
    let result = core.call(&method, args).await;
    match &result {
        Ok(_) => log::info!("core_call {method}: ok"),
        Err(e) => log::info!("core_call {method}: {:?} {}", e.code, e.message),
    }
    result
}

/// The core's data folder (the OS app-data folder), for the front end's tauri transport.
#[tauri::command]
fn data_dir(dir: State<'_, DataDir>) -> String {
    dir.0.to_string_lossy().into_owned()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Registered first, as the plugin asks: a second launch exits and focuses this window instead.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(
            tauri_plugin_log::Builder::default()
                .level(log::LevelFilter::Info)
                .build(),
        )
        .plugin(tauri_plugin_shell::init())
        .setup(|app| {
            // ~/Library/Application Support/<identifier> on macOS, %APPDATA%\<identifier> on Windows.
            let data_dir = app.path().app_data_dir()?;
            log::info!("data folder: {}", data_dir.display());
            app.manage(Core::new(CoreConfig {
                data_dir: data_dir.clone(),
            }));
            app.manage(DataDir(data_dir));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![core_call, data_dir])
        .run(tauri::generate_context!())
        .expect("HelloFork failed to start");
}
