# Handoff: install, update and the "Stopped after" bug

Read this first, then README.md. Rules: no code comments, no visual redesign, no new dependencies unless a step below names one.

## What was wrong

| Symptom | Cause | Evidence | State |
| --- | --- | --- | --- |
| Desktop app only opens web links | The only published launcher release is v0.1.0. Its Rust code has no install or update command and its cards only open `webUrl`. v0.2.0 built, but is not public. The v0.2.1 macOS job was cancelled, so the draft job never ran. v0.1.0 cannot update itself. | GitHub releases, tags and Actions runs on 2026-12-31 | Needs release 0.3.0, installed by hand once |
| Only M can be installed | Quoin-M has installers. Quoin-V v0.1.0 has no files. Quoin-D has no release. | GitHub releases | Needs step 3 |
| Apps show "Stopped after 8000 ms" or "15000 ms" | `kit-runtime/index.js` starts its timer when it creates the worker, so downloading and compiling the engine uses up the run budget. M, D and V share this file. | `tests/` reproduces it with a slow-loading worker. All three live sites loaded normally in our browser, so it was not reproduced on the live sites or the owner's machine. | Fix in `fixes/kit-runtime/index.js`, needs step 1 |
| v0.2.1 could look frozen | It checked apps one after another with no time limit, Open could install silently, and the launcher replaced itself at startup without asking. | Old `apps.rs` and `lib.rs` | Rewritten |

## UX contract

- The large button never installs. It is Open when installed, otherwise Launch (web).
- The second button is the only other action: Install, Update, Web, Retry, or progress. No button when there is nothing to offer.
- The pill on the art says the state: Installed, Update, Desktop version available, Web only, Check failed.
- The launcher updates only when the user clicks Update launcher.
- An error names the app and leaves the card usable.
- Web shows Download only when a build fits the visitor's system. Phones get web links only.

## Where things live

- `web/core/releases.js`: system detection, release choice, 10 minute cache.
- `web/core/state.js`: pure function from app state to labels and actions. Change UX here first, with a test.
- `web/core/desktop.js`: desktop controller. `web/app.js` only draws.
- `src-tauri/src/apps.rs`: release choice, streamed download, checksum, install, launch.
- `src-tauri/src/lib.rs`: commands `installed_apps`, `check_apps`, `open_app`, `install_app`.

`suffixes` in releases.js and `fits` in apps.rs must agree.

## Steps, in order

### 1. Fix the timeout in Quoin-M, Quoin-D and Quoin-V

1. Replace the kit-runtime file with `fixes/kit-runtime/index.js`. Paths: M and V `packages/kit-runtime/index.js`, D `vendor/packages/kit-runtime/index.js`. The app repos say Kit files stay unchanged; the owner must approve this exception.
2. Add `self.postMessage({protocol:1,type:'ready'})` as the last line of every worker started through Runtime: M `worker.js`, D `engines/dax/worker.js`, V `engines/vba/worker.js`, and any worker used with `operation:'workbook'`. Search each repo for `new Runtime(`.
3. A worker without that line still works, but its limit becomes 60 seconds.

Done when:
- [ ] With the browser cache disabled and network set to Slow 4G, each app reaches its first result with no "Stopped after" text. Record the old build failing or passing under the same setting.
- [ ] A deliberately endless run still stops at 8 s (M, V) or 15 s (D).
- [ ] The owner opens all three from the launcher on the machine that failed. If it still stops, the cause is elsewhere: capture the exact text, the Network tab and the Console before changing code.

### 2. Compile and release launcher 0.3.0

The Rust code in this commit has not been compiled. Start here if CI is red.

Done when:
- [ ] `test.yml` is green on Windows, macOS and Linux.
- [ ] `cargo test --locked --manifest-path src-tauri/Cargo.toml -- --include-ignored` installs the real Quoin M on each system.
- [ ] Tag v0.3.0 produces a draft with .exe, .dmg and .AppImage. A cancelled macOS job blocks the draft: re-run it.
- [ ] The owner publishes the draft. Before that, the web page offers v0.1.0.
- [ ] Update launcher is tested from 0.3.0 to a later test release on each system.

### 3. Package Quoin-D and Quoin-V

Needed names: product `Quoin D` / `Quoin V`, binary `quoin-d` / `quoin-v`, files ending `_x64-setup.exe`, `_aarch64.dmg` or `_universal.dmg`, `_amd64.AppImage`. Copy the packaging Quoin-M uses.

Done when:
- [ ] Each release has files with a `sha256:` digest in the GitHub API.
- [ ] Both cards change from Web only to Install with no launcher code change.

### 4. Check by hand on Windows, macOS and Linux

- [ ] Fresh system: M shows Launch and Install. Install shows progress, then Open and Web.
- [ ] Open starts the desktop app, not the browser.
- [ ] With an older M installed: pill says Update, Open still opens the old version, Update replaces it.
- [ ] Network off: installed apps still open, the row says Check failed, nothing freezes.
- [ ] Network cut during a download: error appears, the button returns, no `.part` file remains, the old app still opens.
- [ ] Clicking Install twice starts one download.
- [ ] Unsigned builds: record what SmartScreen and Gatekeeper show. Signing is an owner decision.
- [ ] Web on each system: Download gives the right file. Intel Mac must not be offered an `_aarch64.dmg`; Safari and Firefox do not report the chip, so they assume Apple silicon.
- [ ] Vercel: no CSP error for api.github.com.
- [ ] Compare with `docs/screenshot.png` at 375, 768, 1000, 1180 and 1920 px, light and dark.

## Already checked

`tests/index.html` passes 13 of 13 in a headless browser. The desktop test uses a mocked Tauri bridge: it proves the interface, not real installs. The web page was viewed at 1280 px and 390 px.

Run: `node tests/node.mjs`, then `python3 -m http.server 8080` from the root and open http://localhost:8080/tests/.
