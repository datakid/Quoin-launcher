use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    ffi::{OsStr, OsString},
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc,
    time::Duration,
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

fn outside(
    vars: impl Iterator<Item = (OsString, OsString)>,
    mount: &str,
) -> Vec<(OsString, Option<String>)> {
    vars.filter_map(|(key, value)| {
        let value = value.to_str().filter(|v| v.contains(mount))?;
        let kept: Vec<&str> = value.split(':').filter(|p| !p.starts_with(mount)).collect();
        Some((key, (!kept.is_empty()).then(|| kept.join(":"))))
    })
    .collect()
}

pub fn command(program: impl AsRef<OsStr>) -> Command {
    let mut cmd = Command::new(program);
    if let Some(mount) = std::env::var("APPDIR").ok().filter(|m| !m.is_empty()) {
        for (key, value) in outside(std::env::vars_os(), &mount) {
            match value {
                Some(value) => cmd.env(key, value),
                None => cmd.env_remove(key),
            };
        }
        for key in ["APPDIR", "APPIMAGE", "ARGV0", "OWD"] {
            cmd.env_remove(key);
        }
    }
    cmd
}

fn fits(name: &str, os: &str, arch: &str) -> bool {
    match (os, arch) {
        ("windows", _) => name.ends_with("_x64-setup.exe"),
        ("macos", "aarch64") => name.ends_with("_universal.dmg") || name.ends_with("_aarch64.dmg"),
        ("macos", _) => name.ends_with("_universal.dmg") || name.ends_with("_x64.dmg"),
        ("linux", "x86_64") => name.ends_with("_amd64.AppImage"),
        _ => false,
    }
}

fn http(e: ureq::Error) -> String {
    match e {
        ureq::Error::StatusCode(403 | 429) => {
            "GitHub is limiting requests from this network. Try again in an hour.".into()
        }
        e => format!("Could not reach GitHub: {e}"),
    }
}

fn agent(limit: Duration) -> ureq::Agent {
    let tls = TlsConfig::builder()
        .root_certs(RootCerts::PlatformVerifier)
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_global(Some(limit))
        .build()
        .into()
}

fn get(url: &str) -> Res<Vec<u8>> {
    let mut req = agent(Duration::from_secs(20))
        .get(url)
        .header("User-Agent", "quoin-launcher");
    if cfg!(test) && url.starts_with("https://api.github.com/") {
        if let Ok(t) = std::env::var("GITHUB_TOKEN") {
            req = req.header("Authorization", &format!("Bearer {t}"));
        }
    }
    req.call()
        .map_err(http)?
        .body_mut()
        .with_config()
        .limit(8 << 20)
        .read_to_vec()
        .map_err(http)
}

const FRESH: Duration = Duration::from_secs(15 * 60);

pub struct Release {
    pub version: String,
    url: String,
    digest: String,
    size: u64,
}

fn pick(list: &[Value], os: &str, arch: &str) -> Option<Release> {
    list.iter().filter(|r| r["draft"] == false).find_map(|r| {
        let a = r["assets"]
            .as_array()?
            .iter()
            .find(|a| fits(a["name"].as_str().unwrap_or(""), os, arch))?;
        Some(Release {
            version: r["tag_name"].as_str()?.trim_start_matches('v').into(),
            url: a["browser_download_url"].as_str()?.into(),
            digest: a["digest"].as_str()?.strip_prefix("sha256:")?.into(),
            size: a["size"].as_u64().unwrap_or(0),
        })
    })
}

fn cached(
    file: &Path,
    max_age: Duration,
    fetch: impl FnOnce() -> Res<Vec<u8>>,
) -> (Vec<Value>, Option<String>) {
    let parse = |body: &[u8]| serde_json::from_slice::<Vec<Value>>(body).map_err(err);
    let saved = || fs::read(file).ok().and_then(|b| parse(&b).ok());
    let age = fs::metadata(file)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok());
    if age.is_some_and(|a| a < max_age) {
        if let Some(list) = saved() {
            return (list, None);
        }
    }
    match fetch().and_then(|body| parse(&body).map(|list| (list, body))) {
        Ok((list, body)) => {
            if let Some(dir) = file.parent() {
                let _ = fs::create_dir_all(dir);
            }
            let _ = fs::write(file, body);
            (list, None)
        }
        Err(e) => (saved().unwrap_or_default(), Some(e)),
    }
}

pub fn latest(id: &str, dir: &Path, force: bool) -> (Option<Release>, Option<String>) {
    let repo = match spec(id) {
        Ok(s) => s.0,
        Err(e) => return (None, Some(e)),
    };
    let max_age = if force { Duration::ZERO } else { FRESH };
    let (list, error) = cached(&dir.join(format!("{id}.json")), max_age, || {
        get(&format!(
            "https://api.github.com/repos/datakid/{repo}/releases?per_page=10"
        ))
    });
    (
        pick(&list, std::env::consts::OS, std::env::consts::ARCH),
        error,
    )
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
        let out = command("dpkg-query")
            .args(["-W", "-f=${Version}", bin])
            .output()
            .ok()?;
        let exe = Path::new("/usr/bin").join(bin);
        (out.status.success() && exe.exists())
            .then(|| (String::from_utf8_lossy(&out.stdout).into(), exe))
    })
}

type Progress<'a> = &'a dyn Fn(u64, u64);

fn save(mut from: impl Read, r: &Release, part: &Path, progress: Progress) -> Res<()> {
    let mut file = fs::File::create(part).map_err(err)?;
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    let mut done = 0;
    loop {
        let n = from
            .read(&mut buf)
            .map_err(|e| format!("Download interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(err)?;
        hash.update(&buf[..n]);
        done += n as u64;
        progress(done, r.size);
    }
    file.sync_all().map_err(err)?;
    let sum: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if sum != r.digest {
        return Err("Download did not match its checksum".into());
    }
    Ok(())
}

struct Watched {
    chunks: mpsc::Receiver<io::Result<Vec<u8>>>,
    pending: io::Cursor<Vec<u8>>,
    idle: Duration,
}

fn watched(mut from: impl Read + Send + 'static, idle: Duration) -> Watched {
    let (send, chunks) = mpsc::sync_channel(4);
    std::thread::spawn(move || {
        let mut buf = vec![0u8; 1 << 16];
        loop {
            let chunk = from.read(&mut buf).map(|n| buf[..n].to_vec());
            let more = matches!(&chunk, Ok(c) if !c.is_empty());
            if send.send(chunk).is_err() || !more {
                break;
            }
        }
    });
    Watched {
        chunks,
        pending: io::Cursor::default(),
        idle,
    }
}

impl Read for Watched {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let n = self.pending.read(out)?;
        if n > 0 {
            return Ok(n);
        }
        match self.chunks.recv_timeout(self.idle) {
            Ok(chunk) => {
                self.pending = io::Cursor::new(chunk?);
                self.pending.read(out)
            }
            Err(mpsc::RecvTimeoutError::Timeout) => Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "the connection stalled",
            )),
            Err(mpsc::RecvTimeoutError::Disconnected) => Ok(0),
        }
    }
}

fn download(r: &Release, dir: &Path, file: &str, progress: Progress) -> Res<PathBuf> {
    if !r.url.starts_with("https://github.com/datakid/") {
        return Err("Unexpected download address".into());
    }
    fs::create_dir_all(dir).map_err(err)?;
    let res = agent(Duration::from_secs(1800))
        .get(&r.url)
        .header("User-Agent", "quoin-launcher")
        .call()
        .map_err(http)?;
    let body = res.into_body().into_with_config().limit(400 << 20).reader();
    let body = watched(body, Duration::from_secs(60));
    let part = dir.join(format!("{file}.part"));
    if let Err(e) = save(body, r, &part, progress) {
        let _ = fs::remove_file(&part);
        return Err(e);
    }
    let path = dir.join(file);
    fs::rename(&part, &path).map_err(err)?;
    Ok(path)
}

fn replace(new: &Path, target: &Path) -> Res<()> {
    let old = target.with_extension("old");
    let _ = fs::remove_dir_all(&old);
    let had = target.exists();
    if had {
        fs::rename(target, &old).map_err(err)?;
    }
    if let Err(e) = fs::rename(new, target) {
        if had {
            let _ = fs::rename(&old, target);
        }
        return Err(err(e));
    }
    let _ = fs::remove_dir_all(old);
    Ok(())
}

fn run(cmd: &mut Command) -> Res<()> {
    let s = cmd.status().map_err(err)?;
    s.success()
        .then_some(())
        .ok_or_else(|| format!("Installer failed: {s}"))
}

pub fn self_image() -> Option<PathBuf> {
    std::env::var_os("APPIMAGE").map(PathBuf::from)
}

#[cfg(windows)]
pub fn updates_itself(dir: &Path) -> bool {
    let real = |p: PathBuf| fs::canonicalize(p).ok();
    installed("launcher", dir)
        .zip(std::env::current_exe().ok())
        .is_some_and(|((_, exe), own)| real(exe) == real(own))
}

#[cfg(not(windows))]
pub fn updates_itself(_dir: &Path) -> bool {
    cfg!(target_os = "macos") || self_image().is_some()
}

#[cfg(windows)]
fn running(bin: &str) -> bool {
    use std::os::windows::process::CommandExt;
    let image = format!("{bin}.exe");
    Command::new("tasklist")
        .args(["/NH", "/FO", "CSV", "/FI", &format!("IMAGENAME eq {image}")])
        .creation_flags(0x0800_0000)
        .output()
        .is_ok_and(|o| {
            String::from_utf8_lossy(&o.stdout)
                .to_lowercase()
                .contains(&image)
        })
}

#[cfg(not(windows))]
fn running(bin: &str) -> bool {
    command("pgrep")
        .args(["-x", bin])
        .output()
        .is_ok_and(|o| o.status.success())
}

fn closed(id: &str) -> Res<()> {
    let (_, name, bin) = spec(id)?;
    if id != "launcher" && !cfg!(target_os = "linux") && running(bin) {
        return Err(format!("Close {name}, then try again"));
    }
    Ok(())
}

fn bundle(exe: &Path) -> Option<PathBuf> {
    let app = exe
        .ancestors()
        .find(|p| p.extension().is_some_and(|e| e == "app"))?;
    let path = app.to_str()?;
    (!path.contains("/AppTranslocation/") && !path.starts_with("/Volumes/"))
        .then(|| app.to_path_buf())
}

pub fn install(id: &str, r: &Release, dir: &Path, progress: Progress) -> Res<Option<PathBuf>> {
    let (_, name, bin) = spec(id)?;
    closed(id)?;
    if cfg!(windows) {
        let file = download(r, dir, &format!("{bin}-setup.exe"), progress)?;
        if id == "launcher" {
            Command::new(file)
                .args(["/P", "/R", "/UPDATE"])
                .spawn()
                .map_err(err)?;
        } else {
            let done = closed(id).and_then(|_| run(Command::new(&file).arg("/S")));
            let _ = fs::remove_file(file);
            done?;
        }
        Ok(None)
    } else if cfg!(target_os = "macos") {
        let file = download(r, dir, &format!("{bin}.dmg"), progress)?;
        let mount = dir.join(format!("{bin}-mount"));
        let own = std::env::current_exe()
            .ok()
            .filter(|_| id == "launcher")
            .and_then(|exe| bundle(&exe));
        let app = format!("{name}.app");
        let target = match own.or_else(|| installed(id, dir).map(|(_, p)| p)) {
            Some(path) => path,
            None => Path::new(&std::env::var("HOME").map_err(err)?)
                .join("Applications")
                .join(&app),
        };
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(err)?;
        }
        run(Command::new("hdiutil")
            .args(["attach", "-nobrowse", "-mountpoint"])
            .arg(&mount)
            .arg(&file))?;
        let fresh = target.with_extension("new");
        let _ = fs::remove_dir_all(&fresh);
        let copied = run(Command::new("ditto").arg(mount.join(&app)).arg(&fresh));
        let _ = run(Command::new("hdiutil").arg("detach").arg(&mount));
        let _ = fs::remove_file(file);
        if let Err(e) = copied {
            let _ = fs::remove_dir_all(&fresh);
            return Err(e);
        }
        if let Err(e) = closed(id) {
            let _ = fs::remove_dir_all(&fresh);
            return Err(e);
        }
        replace(&fresh, &target)?;
        Ok(Some(target))
    } else if id == "launcher" {
        let target = self_image().ok_or("Update this copy with your package manager")?;
        let path = download(r, dir, &format!("{bin}-update.AppImage"), progress)?;
        let fresh = target.with_extension("new");
        fs::copy(&path, &fresh).map_err(err)?;
        let _ = fs::remove_file(path);
        run(command("chmod").arg("755").arg(&fresh))?;
        fs::rename(&fresh, &target).map_err(err)?;
        Ok(Some(target))
    } else {
        let old = installed(id, dir);
        let target = format!("{bin}_{}.AppImage", r.version);
        let path = download(r, dir, &target, progress)?;
        run(command("chmod").arg("755").arg(&path))?;
        if let Some((_, p)) = old.filter(|(_, p)| p.starts_with(dir) && *p != path) {
            let _ = fs::remove_file(p);
        }
        Ok(Some(path))
    }
}

pub fn launch(path: &Path) -> Res<()> {
    let mut cmd = if cfg!(target_os = "macos") {
        let mut c = Command::new("open");
        c.arg(path);
        c
    } else {
        command(path)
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
    stayed_open(cmd.spawn().map_err(err)?)
}

fn stayed_open(mut child: std::process::Child) -> Res<()> {
    for _ in 0..60 {
        if let Some(status) = child.try_wait().map_err(err)? {
            return status
                .success()
                .then_some(())
                .ok_or_else(|| "The app closed right after opening".into());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

pub fn status(
    id: &str,
    have: Option<String>,
    (found, error): (Option<Release>, Option<String>),
) -> Value {
    let new = found.map(|r| r.version);
    let update = matches!((&have, &new), (Some(a), Some(b)) if parts(b) > parts(a));
    json!({ "id": id, "installed": have, "latest": new, "update": update, "error": error })
}

pub fn open(id: &str, dir: &Path) -> Res<()> {
    let (_, path) = installed(id, dir).ok_or("This app is no longer installed")?;
    launch(&path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare() {
        assert!(parts("v0.10.0") > parts("0.9.9-alpha"));
    }

    fn release(tag: &str, draft: bool, names: &[&str]) -> Value {
        let assets: Vec<Value> = names
            .iter()
            .map(|n| json!({ "name": n, "size": 3, "digest": "sha256:aa", "browser_download_url": format!("https://github.com/datakid/x/{n}") }))
            .collect();
        json!({ "tag_name": tag, "draft": draft, "assets": assets })
    }

    #[test]
    fn picks_newest_published_build_for_the_system() {
        let list = [
            release("v0.3.0", true, &["Q_0.3.0_x64-setup.exe"]),
            release("v0.2.0", false, &[]),
            release(
                "v0.1.3-alpha",
                false,
                &[
                    "Q_0.1.3_aarch64.dmg",
                    "Q_0.1.3_x64-setup.exe",
                    "Q_0.1.3_amd64.AppImage",
                ],
            ),
        ];
        for (os, arch) in [
            ("windows", "x86_64"),
            ("macos", "aarch64"),
            ("linux", "x86_64"),
        ] {
            assert_eq!(pick(&list, os, arch).unwrap().version, "0.1.3-alpha");
        }
        assert!(pick(&list, "macos", "x86_64").is_none());
        assert!(pick(&list, "linux", "aarch64").is_none());
    }

    #[test]
    fn status_reports_updates_and_errors() {
        let list = [release("v0.2.0", false, &["Q_0.2.0_x64-setup.exe"])];
        let found = || (pick(&list, "windows", "x86_64"), None);
        assert_eq!(status("m", Some("0.1.9".into()), found())["update"], true);
        assert_eq!(status("m", Some("0.2.0".into()), found())["update"], false);
        assert_eq!(status("m", None, found())["update"], false);
        assert_eq!(
            status("m", None, (None, Some("offline".into())))["error"],
            "offline"
        );
    }

    struct Halts(bool);

    impl Read for Halts {
        fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
            if std::mem::replace(&mut self.0, true) {
                std::thread::sleep(Duration::from_secs(5));
                return Ok(0);
            }
            out[..3].copy_from_slice(b"abc");
            Ok(3)
        }
    }

    #[test]
    fn a_stalled_download_gives_up_and_a_whole_one_arrives() {
        let mut got = Vec::new();
        let stalled = watched(Halts(false), Duration::from_millis(200)).read_to_end(&mut got);
        assert_eq!(stalled.unwrap_err().kind(), io::ErrorKind::TimedOut);
        assert_eq!(got, b"abc");
        let whole = vec![7u8; 200_000];
        let mut got = Vec::new();
        watched(io::Cursor::new(whole.clone()), Duration::from_secs(5))
            .read_to_end(&mut got)
            .unwrap();
        assert_eq!(got, whole);
    }

    #[test]
    fn save_checks_the_checksum() {
        let part = std::env::temp_dir().join(format!("quoin-save-{}", std::process::id()));
        let mut r = Release {
            version: "1.0.0".into(),
            url: String::new(),
            digest: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
            size: 3,
        };
        let seen = std::cell::Cell::new((0, 0));
        save(&b"abc"[..], &r, &part, &|a, b| seen.set((a, b))).unwrap();
        assert_eq!(seen.get(), (3, 3));
        r.digest = "00".into();
        assert!(save(&b"abc"[..], &r, &part, &|_, _| {}).is_err());
        fs::remove_file(part).unwrap();
    }

    #[test]
    fn replace_keeps_the_old_copy_when_the_new_one_is_missing() {
        let dir = std::env::temp_dir().join(format!("quoin-replace-{}", std::process::id()));
        let target = dir.join("Quoin M.app");
        fs::create_dir_all(&target).unwrap();
        assert!(replace(&dir.join("missing"), &target).is_err());
        assert!(target.exists());
        let fresh = dir.join("Quoin M.new");
        fs::create_dir_all(fresh.join("inside")).unwrap();
        replace(&fresh, &target).unwrap();
        assert!(target.join("inside").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn launched_apps_do_not_inherit_the_appimage_paths() {
        let vars = [
            ("LD_LIBRARY_PATH", "/tmp/.mount_Q/usr/lib:/opt/lib"),
            ("GTK_PATH", "/tmp/.mount_Q/usr/lib/gtk"),
            ("HOME", "/home/a"),
        ]
        .map(|(k, v)| (OsString::from(k), OsString::from(v)));
        assert_eq!(
            outside(vars.into_iter(), "/tmp/.mount_Q"),
            [
                ("LD_LIBRARY_PATH".into(), Some("/opt/lib".into())),
                ("GTK_PATH".into(), None),
            ]
        );
    }

    #[cfg(unix)]
    #[test]
    fn an_app_that_dies_at_start_is_reported() {
        let start =
            |script: &str| stayed_open(Command::new("sh").args(["-c", script]).spawn().unwrap());
        assert!(start("exit 1").is_err());
        assert!(start("exit 0").is_ok());
        assert!(start("sleep 30").is_ok());
    }

    #[test]
    fn saved_releases_survive_a_failed_check() {
        let file = std::env::temp_dir().join("quoin-cache/m.json");
        let _ = fs::remove_file(&file);
        let none = cached(&file, FRESH, || Err("offline".into()));
        assert_eq!((none.0.len(), none.1.as_deref()), (0, Some("offline")));
        let first = cached(&file, FRESH, || Ok(b"[{}]".to_vec()));
        assert_eq!((first.0.len(), first.1), (1, None));
        let fresh = cached(&file, FRESH, || panic!("fetched a fresh copy"));
        assert_eq!(fresh.0.len(), 1);
        let stale = cached(&file, Duration::ZERO, || Err("limited".into()));
        assert_eq!((stale.0.len(), stale.1.as_deref()), (1, Some("limited")));
    }

    #[test]
    fn the_launcher_updates_only_a_bundle_it_can_replace() {
        let exe = |p: &str| bundle(Path::new(p));
        assert_eq!(
            exe("/Users/a/Desktop/Quoin.app/Contents/MacOS/quoin"),
            Some("/Users/a/Desktop/Quoin.app".into())
        );
        assert_eq!(exe("/Volumes/Quoin/Quoin.app/Contents/MacOS/quoin"), None);
        assert_eq!(
            exe("/private/var/x/AppTranslocation/1/d/Quoin.app/Contents/MacOS/quoin"),
            None
        );
    }

    #[test]
    #[ignore]
    fn installs_opens_and_protects_quoin_m() {
        let dir = std::env::temp_dir().join("quoin-test");
        let r = latest("m", &dir, true).0.expect("release");
        install("m", &r, &dir, &|_, _| {}).unwrap();
        let (v, path) = installed("m", &dir).expect("not detected");
        assert_eq!(parts(&v), parts(&r.version));
        if cfg!(target_os = "linux") && std::env::var_os("DISPLAY").is_none() {
            return;
        }
        launch(&path).unwrap();
        std::thread::sleep(Duration::from_secs(20));
        assert!(running("quoin-m"), "Quoin M did not stay open");
        if !cfg!(target_os = "linux") {
            let refused = install("m", &r, &dir, &|_, _| {}).map(drop);
            assert_eq!(refused, Err("Close Quoin M, then try again".into()));
            assert!(running("quoin-m"), "Quoin M was closed");
        }
        let _ = if cfg!(windows) {
            Command::new("taskkill")
                .args(["/F", "/IM", "quoin-m.exe"])
                .status()
        } else {
            Command::new("pkill").args(["-x", "quoin-m"]).status()
        };
    }
}
