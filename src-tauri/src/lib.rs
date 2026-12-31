mod apps;

use std::path::PathBuf;
use tauri::{AppHandle, Manager};

fn dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_local_data_dir()
        .map(|d| d.join("apps"))
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn status(app: AppHandle) -> Result<Vec<serde_json::Value>, String> {
    let dir = dir(&app)?;
    Ok(apps::IDS.iter().map(|id| apps::status(id, &dir)).collect())
}

#[tauri::command(async)]
fn open_app(app: AppHandle, id: String) -> Result<(), String> {
    if !apps::IDS.contains(&id.as_str()) {
        return Err("Unknown app".into());
    }
    apps::open(&id, &dir(&app)?)
}

fn update_self(app: &AppHandle) -> Result<(), String> {
    let Some(r) = apps::latest("launcher")? else {
        return Ok(());
    };
    if apps::parts(&r.version) <= apps::parts(&app.package_info().version.to_string()) {
        return Ok(());
    }
    let dir = dir(app)?;
    apps::install("launcher", &r, &dir)?;
    #[cfg(unix)]
    {
        let (_, path) = apps::installed("launcher", &dir).ok_or("Update not found")?;
        let start = if cfg!(target_os = "macos") {
            "sleep 1; open -n \"$0\""
        } else {
            "sleep 1; exec \"$0\""
        };
        std::process::Command::new("sh")
            .args(["-c", start])
            .arg(path)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    app.exit(0);
    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .invoke_handler(tauri::generate_handler![status, open_app])
        .setup(|app| {
            let handle = app.handle().clone();
            if !cfg!(debug_assertions) {
                std::thread::spawn(move || {
                    if let Err(e) = update_self(&handle) {
                        eprintln!("update: {e}");
                    }
                });
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to run Quoin");
}
