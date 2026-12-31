use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use ureq::tls::{RootCerts, TlsConfig};

type Res<T> = Result<T, String>;
pub const IDS: [&str; 3] = ["m", "d", "v"];

fn spec(id: &str) -> Res<(&'static str, &'static str, &'static str)> {
    match id {
        "m" => Ok(("Quoin-M", "Quoin M", "quoin-m")),
        "d" => Ok(("Quoin-D", "Quoin D", "quoin-d")),
        "v" => Ok(("Quoin-V", "Quoin V", "quoin-v")),
        "launcher" => Ok(("Quoin-launcher", "Quoin", "quoin")),
        _ => Err("Unknown app".into()),
    }
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub fn parts(v: &str) -> Vec<u64> {
    v.trim_start_matches('v')
        .split('-')
        .next()
        .unwrap_or("")
        .split('.')
        .map(|n| n.parse().unwrap_or(0))
        .collect()
}

fn fits(name: &str) -> bool {
    if cfg!(windows) {
        name.ends_with("_x64-setup.exe")
    } else if cfg!(target_os = "macos") {
        let arch = if cfg!(target_arch = "aarch64") {
            "_aarch64.dmg"
        } else {
            "_x64.dmg"
        };
        name.ends_with("_universal.dmg") || name.ends_with(arch)
    } else {
        name.ends_with("_amd64.AppImage")
    }
}

fn get(url: &str) -> Res<Vec<u8>> {
    let tls = TlsConfig::builder()
        .root_certs(RootCerts::PlatformVerifier)
        .build();
    let agent: ureq::Agent = ureq::Agent::config_builder().tls_config(tls).build().into();
    let mut req = agent.get(url).header("User-Agent", "quoin-launcher");
    if cfg!(test) && url.starts_with("https://api.github.com/") {
        if let Ok(t) = std::env::var("GITHUB_TOKEN") {
            req = req.header("Authorization", &format!("Bearer {t}"));
        }
    }
    req.call()
        .map_err(err)?
        .body_mut()
        .with_config()
        .limit(400 << 20)
        .read_to_vec()
        .map_err(err)
}

pub struct Release {
    pub version: String,
    url: String,
    digest: String,
}

pub fn latest(id: &str) -> Res<Option<Release>> {
    let repo = spec(id)?.0;
    let body = get(&format!(
        "https://api.github.com/repos/datakid/{repo}/releases?per_page=10"
    ))?;
    let list: Vec<Value> = serde_json::from_slice(&body).map_err(err)?;
    Ok(list.iter().filter(|r| r["draft"] == false).find_map(|r| {
        let a = r["assets"]
            .as_array()?
            .iter()
            .find(|a| fits(a["name"].as_str().unwrap_or("")))?;
        Some(Release {
            version: r["tag_name"].as_str()?.trim_start_matches('v').into(),
            url: a["browser_download_url"].as_str()?.into(),
            digest: a["digest"].as_str()?.strip_prefix("sha256:")?.into(),
        })
    }))
}

#[cfg(windows)]
pub fn installed(id: &str, _dir: &Path) -> Option<(String, PathBuf)> {
    use winreg::{enums::*, RegKey};
    let (_, name, bin) = spec(id).ok()?;
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE]
        .into_iter()
        .find_map(|root| {
            let key = RegKey::predef(root)
                .open_subkey(format!(
                    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{name}"
                ))
                .ok()?;
            let at: String = key.get_value("InstallLocation").ok()?;
            let exe = Path::new(at.trim_matches('"')).join(format!("{bin}.exe"));
            exe.exists()
                .then(|| (key.get_value("DisplayVersion").unwrap_or_default(), exe))
        })
}

#[cfg(target_os = "macos")]
pub fn installed(id: &str, _dir: &Path) -> Option<(String, PathBuf)> {
    let name = spec(id).ok()?.1;
    let home = std::env::var("HOME").ok()?;
    [
        PathBuf::from("/Applications"),
        Path::new(&home).join("Applications"),
    ]
    .into_iter()
    .find_map(|d| {
        let app = d.join(format!("{name}.app"));
        let out = Command::new("defaults")
            .arg("read")
            .arg(app.join("Contents/Info"))
            .arg("CFBundleShortVersionString")
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| (String::from_utf8_lossy(&out.stdout).trim().into(), app))
    })
}

#[cfg(target_os = "linux")]
pub fn installed(id: &str, dir: &Path) -> Option<(String, PathBuf)> {
    let bin = spec(id).ok()?.2;
    let prefix = format!("{bin}_");
    let own = fs::read_dir(dir)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|f| {
            let v = f
                .file_name()
                .to_str()?
                .strip_prefix(&prefix)?
                .strip_suffix(".AppImage")?
                .to_string();
            Some((v, f.path()))
        })
        .max_by_key(|(v, _)| parts(v));
    own.or_else(|| {
        let out = Command::new("dpkg-query")
            .args(["-W", "-f=${Version}", bin])
            .output()
            .ok()?;
        let exe = Path::new("/usr/bin").join(bin);
        (out.status.success() && exe.exists())
            .then(|| (String::from_utf8_lossy(&out.stdout).into(), exe))
    })
}

fn download(r: &Release, dir: &Path, file: &str) -> Res<PathBuf> {
    if !r.url.starts_with("https://github.com/datakid/") {
        return Err("Unexpected download address".into());
    }
    let data = get(&r.url)?;
    let hash: String = Sha256::digest(&data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if hash != r.digest {
        return Err("Download did not match its checksum".into());
    }
    fs::create_dir_all(dir).map_err(err)?;
    let path = dir.join(file);
    fs::write(&path, data).map_err(err)?;
    Ok(path)
}

fn run(cmd: &mut Command) -> Res<()> {
    let s = cmd.status().map_err(err)?;
    s.success()
        .then_some(())
        .ok_or_else(|| format!("Installer failed: {s}"))
}

pub fn install(id: &str, r: &Release, dir: &Path) -> Res<()> {
    let (_, name, bin) = spec(id)?;
    if cfg!(windows) {
        let file = download(r, dir, &format!("{bin}-setup.exe"))?;
        if id == "launcher" {
            Command::new(file)
                .args(["/P", "/R", "/UPDATE"])
                .spawn()
                .map_err(err)?;
        } else {
            run(Command::new(file).arg("/S"))?;
        }
    } else if cfg!(target_os = "macos") {
        let file = download(r, dir, &format!("{bin}.dmg"))?;
        let mount = dir.join(format!("{bin}-mount"));
        let apps = match installed(id, dir) {
            Some((_, app)) => app.parent().map(Path::to_path_buf).unwrap_or_default(),
            None => Path::new(&std::env::var("HOME").map_err(err)?).join("Applications"),
        };
        fs::create_dir_all(&apps).map_err(err)?;
        run(Command::new("hdiutil")
            .args(["attach", "-nobrowse", "-mountpoint"])
            .arg(&mount)
            .arg(&file))?;
        let app = format!("{name}.app");
        let _ = fs::remove_dir_all(apps.join(&app));
        let copied = run(Command::new("ditto")
            .arg(mount.join(&app))
            .arg(apps.join(&app)));
        let _ = run(Command::new("hdiutil").arg("detach").arg(&mount));
        let _ = fs::remove_file(file);
        copied?;
    } else {
        let old = installed(id, dir);
        let target = format!("{bin}_{}.AppImage", r.version);
        let path = download(r, dir, &target)?;
        run(Command::new("chmod").arg("755").arg(&path))?;
        if let Some((_, p)) = old.filter(|(_, p)| p.starts_with(dir) && *p != path) {
            let _ = fs::remove_file(p);
        }
    }
    Ok(())
}

pub fn launch(path: &Path) -> Res<()> {
    let mut cmd = if cfg!(target_os = "macos") {
        let mut c = Command::new("open");
        c.arg(path);
        c
    } else {
        Command::new(path)
    };
    let appimage = path.extension().is_some_and(|e| e == "AppImage");
    let fuse = [
        "/usr/lib/x86_64-linux-gnu",
        "/usr/lib64",
        "/usr/lib",
        "/lib/x86_64-linux-gnu",
    ]
    .iter()
    .any(|d| Path::new(d).join("libfuse.so.2").exists());
    if appimage && !fuse {
        cmd.env("APPIMAGE_EXTRACT_AND_RUN", "1");
    }
    cmd.spawn().map(drop).map_err(err)
}

pub fn status(id: &str, dir: &Path) -> Value {
    let have = installed(id, dir).map(|(v, _)| v);
    let new = latest(id).ok().flatten().map(|r| r.version);
    let update = matches!((&have, &new), (Some(a), Some(b)) if parts(b) > parts(a));
    json!({ "id": id, "installed": have, "latest": new, "update": update })
}

pub fn open(id: &str, dir: &Path) -> Res<()> {
    let have = installed(id, dir);
    let new = match latest(id) {
        Err(e) if have.is_none() => return Err(format!("Could not reach GitHub releases: {e}")),
        r => r.unwrap_or(None),
    };
    if let Some(r) = new {
        if have
            .as_ref()
            .is_none_or(|(v, _)| parts(&r.version) > parts(v))
        {
            install(id, &r, dir)?;
        }
    }
    let (_, path) = installed(id, dir).ok_or("No desktop release for this system yet")?;
    launch(&path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare() {
        assert!(parts("v0.10.0") > parts("0.9.9-alpha"));
    }

    #[test]
    #[ignore]
    fn installs_quoin_m() {
        let dir = std::env::temp_dir().join("quoin-test");
        let r = latest("m").unwrap().expect("release");
        install("m", &r, &dir).unwrap();
        let (v, path) = installed("m", &dir).expect("not detected");
        assert_eq!(parts(&v), parts(&r.version));
        assert!(path.exists());
    }
}
