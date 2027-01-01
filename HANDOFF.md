# Handoff

Rules: no code comments, no visual redesign, no new dependencies without a reason.

## State

| Part | State |
| --- | --- |
| Timeout fix, Quoin-M | Merged to main and deployed. The `m2-dv` branch has its own runtime with a 120 s limit; merging it will conflict in `kit-runtime/index.js` and the three worker files. |
| Timeout fix, Quoin-D and Quoin-V | Committed on `fix/stopped-after`, not pushed. |
| Desktop apps for D (0.1.0) and V (0.2.0) | Committed on the same branches, not pushed. |
| Launcher 0.3.0 | Committed on `release/0.3.0`, not pushed. |

## Checked on Linux

- Slow engine load: old M, D and V show "Stopped after"; new builds show results. An endless run still stops at 8 s (M, V) and 15 s (D).
- Launcher tests, 15 of 15. Rust tests, including a real Quoin M install.
- The real launcher installed Quoin M and opened it.
- D and V desktop builds start, calculate and save an export.
- Launcher Windows and macOS code type-checks. It has not run there.

## Left, in order

1. Push the three branches. The token needs Contents and Workflows write on Quoin-launcher, Quoin-D and Quoin-V.
2. Launcher: `test.yml` green on Windows, macOS and Linux.
3. Tag `v0.3.0` on the launcher branch, publish the draft, install it by hand.
4. Merge the launcher branch to main. Merging first makes Get desktop app offer v0.1.0.
5. D and V: merge to main, run the `desktop` workflow, tag `v0.1.0` (D) and `v0.2.0` (V), publish the drafts. Both cards change from Web only to Install.

## Check by hand on Windows and macOS

- [ ] Install, Open, Update and Update launcher.
- [ ] What SmartScreen and Gatekeeper show for unsigned builds.
- [ ] D and V: Export saves a file.
- [ ] Apps open on the machine that showed "Stopped after". If not, capture the exact text, Network tab and Console.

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
