# Handoff

Rules: no code comments, no visual redesign, no new dependencies without a reason.

## State

Current focus is the desktop launcher. Quoin-M, Quoin-D and Quoin-V continue on their own.

Launcher 0.3.2 is published. Updating 0.3.0 to 0.3.1 and 0.3.1 to 0.3.2 with its own button was run on Linux. CI on Windows, macOS and Linux installs Quoin M and opens it. Windows and macOS also refuse to overwrite it while open.

## Desktop behaviour

- Release lists are saved. A GitHub limit or no network keeps Install working from the saved list.
- On Windows and macOS an install is refused while that app is open.
- The macOS launcher updates the copy it runs from.
- A Windows launcher not installed from the setup exe offers the download page instead of updating itself.
- Open reports an app that dies at start.
- A download with no data for 60 seconds stops with an error.

## Left

- [ ] Quoin-M `v0.1.3-alpha` AppImage needs glibc 2.38 (Ubuntu 24.04 or newer). Building it on `ubuntu-22.04` would widen that. Change belongs in Quoin-M.
- [ ] On Windows and macOS, check Install, Open, Update and Update launcher by hand.
- [ ] Delete the unused `v0.2.0` draft release.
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
