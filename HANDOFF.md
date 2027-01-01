# Handoff

Rules: no code comments, no visual redesign, no new dependencies without a reason.

## State

| Part | State |
| --- | --- |
| Timeout fix | Merged and deployed for Quoin-M, Quoin-D and Quoin-V web. |
| Launcher 0.3.0 | Published. The website has the platform picker. |
| Quoin-M desktop | `v0.1.3-alpha` published. |
| Quoin-V desktop | `v0.2.0` published. Tagged before the timeout fix. |
| Quoin-D desktop | Pull request #9, not merged. Its README says desktop waits until the web app meets its plan. |

## Checked

- CI and release builds pass on Windows, macOS and Linux. The Quoin M install test passes on all three.
- On Linux the released launcher installed and opened Quoin M. The install code installed Quoin V 0.2.0.
- A simulated slow engine load breaks the old web builds and not the fixed ones.

## Left

- [ ] Install launcher 0.3.0 by hand once on Windows and macOS. Check Install, Open, Update and Update launcher.
- [ ] Note what SmartScreen and Gatekeeper show. Builds are unsigned.
- [ ] Open the web apps on the machine that showed "Stopped after". If it still shows, capture the exact text, Network tab and Console.
- [ ] Decide on D desktop. Merging #9 and tagging `v0.1.1` publishes it at once.
- [ ] The next V release picks up the timeout fix.
- [ ] Merging M's `m2-dv` into main will conflict in `kit-runtime/index.js` and the three worker files.
- [ ] Delete the unused `v0.2.0` draft release on the launcher.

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
