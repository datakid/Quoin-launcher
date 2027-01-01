# Handoff

Rules: no code comments, no visual redesign, no new dependencies without a reason.

## State

Current focus is the desktop launcher. Quoin-M, Quoin-D and Quoin-V continue on their own.

## Desktop behaviour

- Release lists are saved. A GitHub limit or no network keeps Install working from the saved list.
- On Windows and macOS an install is refused while that app is open.
- The macOS launcher updates the copy it runs from.
- A Windows launcher not installed from the setup exe offers the download page instead of updating itself.
- Open reports an app that dies at start.

## Left

- [ ] Quoin-M `v0.1.3-alpha` AppImage needs glibc 2.38 (Ubuntu 24.04 or newer). Building it on `ubuntu-22.04` would widen that. Change belongs in Quoin-M.
- [ ] Install the launcher by hand on Windows and macOS and check Install, Open, Update.
- [ ] Note what SmartScreen and Gatekeeper show. Builds are unsigned.
- [ ] On Linux with NVIDIA, if the window is blank or crashes, start it with `__NV_DISABLE_EXPLICIT_SYNC=1`. Add it to the launcher only if it helps.

## UX contract

- The large button never installs. It is Open when installed, otherwise Launch.
- The second button is the only other action: Install, Update, Web, Retry, progress, or Download on the web.
- The launcher updates only when asked.
- An error names the app and leaves the card usable.
- The web picker lists only platforms that have a build. Phones get web links only.

## Where things live

- `web/core/releases.js`: system detection, release choice, per-platform builds, cache.
- `web/core/state.js`: app state to labels and actions.
- `web/core/desktop.js`: desktop controller. `web/app.js` draws.
- `src-tauri/src/apps.rs`: release choice, download, checksum, install, launch.

`suffixes` in releases.js and `fits` in apps.rs must agree.

Tests: `node tests/node.mjs`, then `python3 -m http.server 8080` and open http://localhost:8080/tests/.
