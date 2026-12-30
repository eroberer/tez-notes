# Tez — notes for Claude

Tez is a fast, native, offline notes app with kanban boards. Rust + GPUI.
Primary target: Windows 10/11 work computers (single user, no network).
macOS Apple Silicon builds are produced by CI as a secondary target.

The full product decisions live in the "Tez – v1 Özellik Listesi" doc and the
screen designs in "Tez – Ekran Tasarımları" (claude.ai artifacts). This file is
the short version for working on the code.

## Layout

```
crates/tez-text   dependency-free helpers (Turkish fold/sort, [[links]], ordering keys, drop rules, Markdown blocks/editing, HTML in/out, code highlighting). Fully unit-tested.
crates/tez-core   data layer: SQLite schema + migrations, Store API, search, alarms, backups, first-run seed. No UI code.
crates/tez-app    GPUI desktop app (binary name: tez). UI only; all data access goes through tez_core::Store.
site/             website source (index.html = English page + template, tr.json = Turkish text)
packaging/windows/  MSI for managed computers (WiX 5.0.2)
docs-it/          guide for IT teams (SCCM, Turkish); not part of the website
docs/             built website for GitHub Pages (don't edit the HTML by hand) + screenshots, fonts
.github/workflows/release.yml   tag v* → Windows x64 zip + MSI and macOS arm64 zip on GitHub Releases
```

## Commands

```sh
cargo run --release              # run the app (default member: tez-app)
cargo test -p tez-text -p tez-core
cargo test -p tez-app            # headless editor tests (gpui test-support)
cargo clippy --workspace -- -D warnings
```

Needs a recent stable Rust (GPUI 0.2.2 is edition 2024 and its dependencies need ≥ 1.89, the workspace `rust-version`; CI uses latest stable).
On macOS without full Xcode (command line tools only, so no `metal` compiler) add `--features tez-app/runtime-shaders` to build/run/clippy; release builds leave it off.

## Product rules (decided — don't change without asking)

- Two levels only: Notebook > Page. No sub-pages, no sections.
- Kanban default columns are English: To Do, In Progress, Done (user can rename/add/delete). No Review column by default.
- Card = title, short plain description (≤ 280 chars), ONE alarm (date+time), links to one or more pages, attachments. No subtasks, no labels in v1.
- Alarms notify only while the app is running (window or minimized). No background process, no tray autostart. Missed alarms are listed on next launch; on first launch the sample overdue card does NOT pop a dialog.
- Pinned notebooks/pages/boards sort first, A–Z in Turkish order (tez_text::cmp_tr); the rest keep drag order.
- No network at all: no sync, no telemetry, no update checks. Fonts bundled.
- No encryption (BitLocker covers it). No OneNote import (paste must work instead). No line-to-card conversion.
- Default data folder: Documents/tez/{notes/tez.db, attachments, backups}. Warn if Documents is synced (OneDrive/iCloud).
- Backups: daily zip (keep 14) + "export everything" zip use the same format; restore always saves a safety backup first.
- First run: light theme (dark is in Settings), sample notebook (2 pages), sample board, one overdue sample card.
- UI copy: no explanatory helper text; screens should explain themselves. Orange (#FF6A3D) only for small accents; primary buttons are dark-on-light (light theme) and light-on-dark (dark theme).
- Interface languages: Turkish and English.

## Code conventions

- Page bodies are stored as Markdown text (`pages.body`). The block editor reads/writes Markdown.
- Times are Unix milliseconds (`tez_core::time`). Ordering columns use `tez_text::key_between` keys, compared byte-wise.
- Search text is folded with `tez_text::fold` both when indexing and when querying.
- Every write that touches page text must update `search_index` and `links` in the same transaction (see `Store::save_page_body`).
- Keep `tez-text` free of dependencies so it always builds and tests offline.
- GPUI is pinned (`gpui = "=0.2.2"`). It is pre-1.0; isolate GPUI-specific code in `tez-app/src/ui`.

## Docs and screenshots stay in step with the app

Any change to what the app looks like or does must be checked against the public docs, in the same change:

- Website: edit `site/index.html` (English) and `site/tr.json` (Turkish, same keys), then run `python3 scripts/build_site.py`. It writes minified `docs/index.html`, `docs/tr/index.html` (own URL for Turkish SEO), `sitemap.xml` and `robots.txt`, and fills in the version from `Cargo.toml`. Commit the built files. The site must stay fast: no frameworks, no third-party requests (fonts are self-hosted subsets from `scripts/site_fonts.py`), images as WebP with `srcset`. It follows the system light/dark setting; the header button overrides it.
- `README.md` (features, download, build steps, version in `git checkout v…` and the tag examples).
- `docs/screenshots/*.webp`: retake with `PYTHON=<venv python with Pillow> scripts/screenshots.sh [scene…]` (macOS, screen unlocked). It builds a debug app, fills a temp folder with `cargo run -p tez-core --example demo_data` (English by default, `SHOT_LANG=tr` for Turkish; light, then dark), opens each scene through the debug-only `TEZ_SHOT` hook (`TezApp::screenshot_view`, window always 1360×860) and writes `<scene>[-dark]-<960|1600|2720>.webp` plus `docs/og.jpg` (`scripts/site_images.py`: 2720 is the Retina capture, lossless; smaller sizes lossy q95). README uses the 2720 ones in a `<picture>` (dark variant for dark GitHub). If the window size changes, update `SHOT_SIZE` in `scripts/build_site.py`.
- Version bumps: `Cargo.toml` (workspace), README, release.yml comment, then `python3 scripts/build_site.py` (the site reads the version from Cargo.toml).

## MSI (SCCM)

For managed Windows computers, next to the portable zip (which stays as it is). Source: `packaging/windows/tez.wxs`, x64, per machine, `Program Files\Tez`.

- **UpgradeCode: `{391A79DE-8693-4BF1-839A-3378517968D5}`. Never change it**, or upgrades stop removing the old version. ProductCode is generated anew on every build; never fix it.
- WiX is pinned to **5.0.2**; don't use v6 or later.
- No custom actions. The MSI must never name or touch user data (`Documents\tez`, `%APPDATA%\tez`, notes, backups).
- Same-version upgrades are allowed on purpose: a company repackages the same version with its own signed tez.exe. Downgrades are refused (exit code 1603).
- It writes `InstallDir` and `Version` to `HKLM\Software\Tez`; uninstalling removes them.
- AppUserModelID `Tez.Notes` is on the MSI's shortcut (`tez.wxs`) and set by the app at startup (`install.rs::APP_ID`); keep both equal. Toasts use it only when the running exe is the one in `InstallDir`; a portable copy keeps `POWERSHELL_APP_ID`.
- `packaging/windows/build-msi.ps1 -ExePath -Version -OutDir` packages a ready-made exe (so a company can sign it first) and writes the MSI, its `.sha256` and a `.json` with ProductCode, UpgradeCode, version and hash.
- `release.yml` builds the MSI after the exe signing steps, then `test-msi.ps1` installs a 0.0.1 test MSI, upgrades, tries a downgrade and uninstalls on the runner, checking files, shortcut, registry, installed apps list and that user files survive.
- `docs-it/SCCM.md` (Turkish) is the guide for IT teams; keep it in step with the MSI.
- WiX builds MSIs only on Windows. Standard directory ids (e.g. `FontsFolder` = C:\Windows\Fonts) must not be reused for our own folders.

## Code signing

Windows releases are signed through SignPath Foundation (free OSS signing); the public policy is `CODE_SIGNING.md`, linked from README and the site's download section and footer.

- Flow (`release.yml`, Windows job, after Build): upload `tez.exe` only as an artifact (`upload-unsigned`) → `signpath/github-action-submit-signing-request@v3` waits up to 24 h for the manual approval → the signed `signed/tez.exe` replaces `target/x86_64-pc-windows-msvc/release/tez.exe` → `Get-AuthenticodeSignature` must say `Valid` and signer `SignPath Foundation`, or the job fails → Package (Windows).
- Runs only when the `SIGNPATH_API_TOKEN` secret is set (job env `SIGNPATH_ENABLED`); without it the zip ships unsigned, as before.
- Repository variables: `SIGNPATH_ORGANIZATION_ID`, `SIGNPATH_PROJECT_SLUG`, `SIGNPATH_SIGNING_POLICY_SLUG`. The workflow token needs `actions: read` so SignPath can fetch the artifact.
- Licenses: Settings → About → License (`ui/license.rs`) shows `LICENSE` and `assets/THIRD_PARTY_LICENSES.txt`, both compiled in. The third-party file is generated by `python3 scripts/third_party_licenses.py` (cargo-about 0.9.3, config `crates/tez-app/about.toml` + `about.hbs`, both release targets, no build/dev deps, fonts from `assets/fonts/*-OFL.txt`). Regenerate and commit it whenever Cargo.lock changes; the release workflow's `licenses` job runs `--check` and blocks the release when it is stale. The file also ships in both release zips.
- tez.exe carries a VERSIONINFO resource (`assets/tez.rc`); its FileVersion/ProductVersion come from the workspace version via `build.rs` (`tez_version.h` in `OUT_DIR`). Never type the version into `tez.rc`.

## Status

Phase 1 (this commit): workspace, tez-text (tested), tez-core (schema, Store, search, links, alarms, archive, backup/restore, import decoding, seed), tez-app skeleton (sidebar, read-only page view with backlinks, board view with add card).

The workspace builds, tests pass and clippy is clean (checked on macOS arm64, Rust 1.100). First run seeds the sample notebook, board and overdue card as expected.

Block editor (phase 2): `tez_text::blocks` (Markdown ↔ blocks, unknown Markdown kept as `Raw`), `tez_text::edit::Doc` (all editing rules, undo/redo, paste-as-Markdown, `[[` query), `tez_text::find`, `tez_text::inline` (styles for display; markers stay visible, dimmed). `tez-app/src/ui/editor.rs` draws blocks with `StyledText` + a `canvas` overlay for caret/selection and handles keys, mouse, IME, autosave (500 ms, flushed on page switch and quit), `[[` suggestions, Ctrl+F find/replace. Headless tests can't check pixel positions (test platform has no text shaping): up/down, Home/End and mouse hit-testing are only checked by hand.

Phase 3 (UI to the screen designs): custom title bar with tabs, sidebar (Today/Overdue, pins, collapse, inline rename), page toolbar and ⋯ menu, board with drag-and-drop and archive drawer, card window (Save = Ctrl+Enter), Ctrl+P palette, Today/Overdue/Trash/Settings screens, in-app alarms checked every 10 s (+ Windows toast via `notify.rs`), missed-alarms dialog.

- Settings can move the database / attachments / backups (`tez_core::relocate`); the choice lives in `locations.txt` in the OS config folder (`tez_core::paths::locations_file`), or in `TEZ_DATA_DIR` when that env var is set (use it for testing; never point tests at `Documents/tez`).
- Themes: `theme.rs` constants are the dark palette; `theme::rgb`/`rgba` map them to the light palette when it is on. A new color constant needs its light value in `theme::light`. UI files must use `theme::rgb`, not `gpui::rgb`.
- Images: a paragraph that is only `![alt](src)` shows the image. `attachments/<name>` resolves to the attachments folder wherever it is. Pasted/dropped/picked images are stored as page attachments.
- Clipboard HTML goes through `arboard` (GPUI has text and images only): paste uses `tez_text::from_html` (Word lists, styles, tables) when `has_formatting`; "Copy for Outlook/Word" writes HTML with images as `data:` URLs.
- Code blocks: `tez_text::highlight` (hand-written lexer, no tree-sitter, keeps tez-text dependency-free). The block header names the language and opens a picker (`highlight::LANGUAGES`); the last pick is the `code_lang` setting.
- Page links `[[Title]]` are drawn as a shaded chip (web links `[label](url)` stay underlined). A click opens the page (a missing page is created in the same notebook); with the caret already inside the link, the click edits it. Clicks on the empty page around the text (anywhere but linked cards and attachments) put the caret at the nearest line end, or the end of the page below the last line. Opening a page focuses the editor with the caret at the end of the text (a new untitled page focuses the title instead).
- Fonts are bundled (`assets/fonts`, OFL; license texts ship in the release zips): Inter (UI), JetBrains Mono NL (code; no ligatures so the caret stays inside `->`), Newsreader italic (logo). App icon: `assets/icon` (`render.swift` regenerates it); `build.rs` embeds `tez.ico` into tez.exe (GPUI loads icon resource 1).
- `.cargo/config.toml` links the MSVC C runtime statically (`+crt-static`) so tez.exe runs without the VC++ Redistributable. The release workflow runs `cargo test --workspace` before building.
- Errors that stop the app (`fatal.rs`): no Documents folder, folders not created, database not opened, window not opened, and panics show a message box on Windows (`windows-sys` MessageBoxW; stderr on macOS) in the system language (the store isn't open yet), then the app quits. Panics are also appended to `crash.log` next to `tez.db`. Don't use `expect`/`unwrap` for things that can fail on a user's machine.
- One Tez per database: `tez_core::DataLock` holds `std::fs::File::try_lock` on `tez.lock` next to `tez.db` until the app quits (the OS releases it on exit or crash). A second start shows "Tez is already open" and quits. Moving the database in Settings locks the new folder first and removes the old lock file; restoring a zip keeps the same folder and lock. Each `TEZ_DATA_DIR` has its own lock; headless tests have none.
- Schema versions: `db::open` refuses a database whose `PRAGMA user_version` is above `db::SCHEMA_VERSION` (`Error::NewerSchema`) before writing anything to it, and `backup::validate_zip` (so also `restore_zip`) reads the same number from the zipped database's header. The app says "made by a newer version of Tez, please update".
- Saving: `EditorEvent::Save { revision, body }`; the editor counts text as saved only when the app calls `mark_saved(revision)` after `save_page_body` succeeds. A failed save keeps the page dirty (next autosave or flush retries) and the error in the error bar; on quit it is shown in a message box.
- Title bar (`ui/titlebar.rs`): the whole bar is `WindowControlArea::Drag`; tabs, the + button, the search box and the window buttons `.occlude()` it so they stay clickable. Windows treats the drag area as the caption (move, Aero Snap, double-click maximize). On macOS GPUI 0.2.2's `start_window_move` does nothing, so a mouse down calls AppKit's `performWindowDragWithEvent` (via `objc`, from a spawned task so its event loop runs outside the GPUI update) and a double click calls `titlebar_double_click`. First window: 1360×860 centered on the main screen, or maximized when that doesn't fit (`main.rs::initial_bounds`).
- Windows-only code (toast, AppUserModelID, icon resource, message box) is not compiled on macOS: check it with the release workflow (`workflow_dispatch`).

## Next steps

1. Check on Windows: toast shows (portable zip: under PowerShell's name; MSI: under Tez), exe/taskbar icon, HTML paste from Word/Outlook and "Copy for Outlook/Word", the error message box (e.g. start a second copy: "Tez zaten açık"), and the first-launch steps in README (Unblock, SmartScreen).
2. PDF export (v1.x).
3. Card archive from the board (context menu) if wanted; images: resize handles / web images are not loaded (no network).
