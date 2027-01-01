mod apps;

use serde_json::{json, Value};
use std::{cell::Cell, collections::HashSet, path::PathBuf, sync::Mutex};
use tauri::{ipc::Channel, AppHandle, Manager};

#[derive(Default)]
struct Busy(Mutex<HashSet<String>>);

fn dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_local_data_dir()
        .map(|d| d.join("apps"))
        .map_err(|e| e.to_string())
}

fn known(id: &str) -> Result<(), String> {
    apps::IDS
        .contains(&id)
        .then_some(())
        .ok_or_else(|| "Unknown app".into())
}

#[tauri::command(async)]
fn installed_apps(app: AppHandle) -> Result<Vec<Value>, String> {
    let dir = dir(&app)?;
    Ok(apps::IDS
        .iter()
        .map(|id| json!({ "id": id, "installed": apps::installed(id, &dir).map(|(v, _)| v) }))
        .collect())
}

#[tauri::command(async)]
fn check_apps(app: AppHandle, force: bool) -> Result<Vec<Value>, String> {
    let dir = dir(&app)?;
    let own = app.package_info().version.to_string();
    let mut rows: Vec<Value> = std::thread::scope(|s| {
        let jobs: Vec<_> = apps::IDS
            .iter()
            .copied()
            .chain(["launcher"])
            .map(|id| {
                let dir = &dir;
                s.spawn(move || (id, apps::latest(id, dir, force)))
            })
            .collect();
        jobs.into_iter()
            .filter_map(|j| j.join().ok())
            .map(|(id, found)| {
                let have = if id == "launcher" {
                    Some(own.clone())
                } else {
                    apps::installed(id, &dir).map(|(v, _)| v)
                };
                apps::status(id, have, found)
            })
            .collect()
    });
    if !apps::updates_itself(&dir) {
        for row in rows.iter_mut().filter(|r| r["id"] == "launcher") {
            row["manual"] = json!(true);
        }
    }
    Ok(rows)
}

#[tauri::command(async)]
fn open_app(app: AppHandle, id: String) -> Result<(), String> {
    known(&id)?;
    apps::open(&id, &dir(&app)?)
}

#[tauri::command(async)]
fn install_app(app: AppHandle, id: String, on: Channel<Value>) -> Result<String, String> {
    if id != "launcher" {
        known(&id)?;
    }
    let busy = app.state::<Busy>();
    if !busy.0.lock().map_err(|e| e.to_string())?.insert(id.clone()) {
        return Err("Already installing".into());
    }
    let result = install(&app, &id, &on);
    if let Ok(mut set) = busy.0.lock() {
        set.remove(&id);
    }
    result
}

fn install(app: &AppHandle, id: &str, on: &Channel<Value>) -> Result<String, String> {
    let dir = dir(app)?;
    let (found, error) = apps::latest(id, &dir, false);
    let release =
        found.ok_or_else(|| error.unwrap_or("No desktop release for this system yet".into()))?;
    let last = Cell::new(u64::MAX);
    let path = apps::install(id, &release, &dir, &|done, total| {
        let percent = (done * 100).checked_div(total).unwrap_or(0).min(100);
        if last.replace(percent) != percent {
            let _ = on.send(json!({ "percent": percent }));
        }
    })?;
    if id == "launcher" {
        restart(app, path)?;
        return Ok(release.version);
    }
    apps::installed(id, &dir)
        .map(|(v, _)| v)
        .ok_or_else(|| "The installer finished but the app was not found".into())
}

fn restart(app: &AppHandle, path: Option<PathBuf>) -> Result<(), String> {
    if let Some(path) = path {
        let start = if cfg!(target_os = "macos") {
            "sleep 1; open -n \"$0\""
        } else {
            "sleep 1; exec \"$0\""
        };
        apps::command("sh")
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
        .manage(Busy::default())
        .invoke_handler(tauri::generate_handler![
            installed_apps,
            check_apps,
            open_app,
            install_app
        ])
        .run(tauri::generate_context!())
        .expect("failed to run Quoin");
}
