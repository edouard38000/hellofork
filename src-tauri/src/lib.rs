//! HelloFork's desktop shell. It owns the window and the app-data folder and has no logic of its own: the
//! front end's tauri transport (`src/adapters/transport/tauri.ts`) sends every call as
//! `core_call { method, args }`, and the shell hands it to [`Core::call`] unchanged. A new core API method
//! (a new line in `crates/hellofork-core/src/api/methods.rs`) is reachable at once, with no change here.
//!
//! Video import's tools: the bundled yt-dlp sidecar (`externalBin`, see `binaries/README.md`) is passed to the core
//! by path, and the core starts it itself, so the window gets no shell permission. ffmpeg isn't bundled: the core
//! downloads it into the data folder, fetched here once at startup so the first import doesn't wait.
//!
//! Updates: a release build checks the latest GitHub release's `latest.json` once at startup (`tauri-plugin-updater`,
//! endpoint and public key in `tauri.conf.json`; the release workflow fills the key in). A newer signed version is
//! downloaded at once. On macOS it is installed straight away (the bundle is swapped in place) and runs from the next
//! launch. On Windows installing closes the app, so it waits until HelloFork quits: a live job is never cut off.

use std::path::PathBuf;
use std::sync::Mutex;

use hellofork_core::{Core, CoreConfig, CoreError};
use serde_json::Value;
use tauri::{AppHandle, Manager, RunEvent, State};
use tauri_plugin_shell::ShellExt;
use tauri_plugin_updater::{Update, UpdaterExt};

/// The core's data folder, as the front end needs it to load data-folder files (`Transport.fileUrl`).
struct DataDir(PathBuf);

/// A downloaded update waiting for HelloFork to quit (Windows, where installing closes the app).
#[derive(Default)]
struct PendingUpdate(Mutex<Option<(Update, Vec<u8>)>>);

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

/// Whether this build carries the updater's public key. Only release builds made by `.github/workflows/release.yml`
/// with the signing key set do; dev and dry-run builds have an empty key and skip the update check.
fn updater_configured(app: &tauri::App) -> bool {
    app.config()
        .plugins
        .0
        .get("updater")
        .and_then(|u| u.get("pubkey"))
        .and_then(Value::as_str)
        .is_some_and(|key| !key.trim().is_empty())
}

/// One update check against the latest GitHub release. A newer signed version is downloaded, then installed now
/// (macOS) or when the app quits (Windows, see [`install_pending`]).
async fn update(app: AppHandle) {
    let updater = match app.updater() {
        Ok(updater) => updater,
        Err(e) => {
            log::info!("updater not available: {e}");
            return;
        }
    };
    let update = match updater.check().await {
        Ok(Some(update)) => update,
        Ok(None) => return log::info!("no update: this is the latest release"),
        Err(e) => return log::info!("update check failed: {e}"),
    };
    log::info!("update {} found, downloading", update.version);
    let bytes = match update.download(|_, _| {}, || {}).await {
        Ok(bytes) => bytes,
        Err(e) => return log::info!("update {} not downloaded: {e}", update.version),
    };
    if cfg!(windows) {
        log::info!(
            "update {} downloaded; it installs when HelloFork quits",
            update.version
        );
        *app.state::<PendingUpdate>()
            .0
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some((update, bytes));
    } else {
        match update.install(bytes) {
            Ok(()) => log::info!(
                "update {} installed; it runs from the next launch",
                update.version
            ),
            Err(e) => log::info!("update {} not installed: {e}", update.version),
        }
    }
}

/// On quit, installs an update [`update`] left waiting. On Windows this starts the installer and ends the process.
fn install_pending(app: &AppHandle) {
    let pending = app
        .state::<PendingUpdate>()
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    if let Some((update, bytes)) = pending
        && let Err(e) = update.install(bytes)
    {
        log::info!("update {} not installed: {e}", update.version);
    }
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
        .plugin(tauri_plugin_updater::Builder::new().build())
        // Share and print (ticket #109): the clipboard and the share sheet for the Recipe text.
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_sharekit::init())
        .setup(|app| {
            // ~/Library/Application Support/<identifier> on macOS, %APPDATA%\<identifier> on Windows, or the
            // absolute folder `HELLOFORK_DATA_DIR` names (a clean folder for a demo run or a test, leaving the real
            // one alone).
            let data_dir = match std::env::var_os("HELLOFORK_DATA_DIR")
                .map(PathBuf::from)
                .filter(|d| d.is_absolute())
            {
                Some(dir) => {
                    std::fs::create_dir_all(&dir)?;
                    // The asset scope in tauri.conf.json covers `$APPDATA/photos`; open the same folder here.
                    app.asset_protocol_scope()
                        .allow_directory(dir.join("photos"), true)?;
                    dir
                }
                None => app.path().app_data_dir()?,
            };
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
            app.manage(PendingUpdate::default());
            if updater_configured(app) {
                tauri::async_runtime::spawn(update(app.handle().clone()));
            } else {
                log::info!("updater: no public key in this build, update check skipped");
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![core_call, data_dir])
        .build(tauri::generate_context!())
        .expect("HelloFork failed to start")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                install_pending(app);
            }
        });
}
