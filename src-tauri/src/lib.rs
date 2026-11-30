//! HelloFork's desktop shell. It owns the window and the app-data folder and has no logic of its own: the
//! front end's tauri transport (`src/adapters/transport/tauri.ts`) sends every call as
//! `core_call { method, args }`, and the shell hands it to [`Core::call`] unchanged. A new core API method
//! (a new line in `crates/hellofork-core/src/api/methods.rs`) is reachable at once, with no change here.
//!
//! Video import's tools: the bundled yt-dlp sidecar (`externalBin`, see `binaries/README.md`) is passed to the core
//! by path, and the core starts it itself, so the window gets no shell permission. ffmpeg isn't bundled: the core
//! downloads it into the data folder, fetched here once at startup so the first import doesn't wait.

use std::path::PathBuf;

use hellofork_core::{Core, CoreConfig, CoreError};
use serde_json::Value;
use tauri::{Manager, State};
use tauri_plugin_shell::ShellExt;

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

/// The yt-dlp sidecar next to the app's executable, as `tauri-plugin-shell` resolves it; `None` (yt-dlp on PATH)
/// when it isn't there, e.g. a dev build made before `scripts/fetch-yt-dlp.sh` ran.
fn bundled_yt_dlp(app: &tauri::App) -> Option<PathBuf> {
    let cmd: std::process::Command = app.shell().sidecar("yt-dlp").ok()?.into();
    let path = PathBuf::from(cmd.get_program());
    path.is_file().then_some(path)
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
            let yt_dlp = bundled_yt_dlp(app);
            log::info!("yt-dlp: {yt_dlp:?}");
            app.manage(Core::new(CoreConfig {
                yt_dlp,
                ..CoreConfig::new(data_dir.clone())
            }));
            let ffmpeg_dir = data_dir.clone();
            tauri::async_runtime::spawn(async move {
                match hellofork_core::video::tools::ensure_ffmpeg(&ffmpeg_dir).await {
                    Ok(p) => log::info!("ffmpeg: {}", p.display()),
                    Err(e) => log::info!("ffmpeg not ready yet: {}", e.message),
                }
            });
            app.manage(DataDir(data_dir));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![core_call, data_dir])
        .run(tauri::generate_context!())
        .expect("HelloFork failed to start");
}
