# Tez — notes for Claude

Tez is a fast, native, offline notes app with kanban boards. Rust + GPUI.
Primary target: Windows 10/11 work computers (single user, no network).
macOS Apple Silicon builds are produced by CI as a secondary target.

The full product decisions live in the "Tez – v1 Özellik Listesi" doc and the
screen designs in "Tez – Ekran Tasarımları" (claude.ai artifacts). This file is
the short version for working on the code.

## Layout

```
crates/tez-text   dependency-free helpers (Turkish fold/sort, [[links]], ordering keys, drop rules). Fully unit-tested.
crates/tez-core   data layer: SQLite schema + migrations, Store API, search, alarms, backups, first-run seed. No UI code.
crates/tez-app    GPUI desktop app (binary name: tez). UI only; all data access goes through tez_core::Store.
docs/             product page (GitHub Pages) + screenshots
.github/workflows/release.yml   tag v* → Windows x64 zip + macOS arm64 zip on GitHub Releases
```

## Commands

```sh
cargo run --release              # run the app (default member: tez-app)
cargo test -p tez-text -p tez-core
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
- First run: dark theme, sample notebook (2 pages), sample board, one overdue sample card.
- UI copy: no explanatory helper text; screens should explain themselves. Orange (#FF6A3D) only for small accents; primary buttons are light-on-dark (dark theme).
- Interface languages: Turkish and English.

## Code conventions

- Page bodies are stored as Markdown text (`pages.body`). The block editor reads/writes Markdown.
- Times are Unix milliseconds (`tez_core::time`). Ordering columns use `tez_text::key_between` keys, compared byte-wise.
- Search text is folded with `tez_text::fold` both when indexing and when querying.
- Every write that touches page text must update `search_index` and `links` in the same transaction (see `Store::save_page_body`).
- Keep `tez-text` free of dependencies so it always builds and tests offline.
- GPUI is pinned (`gpui = "=0.2.2"`). It is pre-1.0; isolate GPUI-specific code in `tez-app/src/ui`.

## Status

Phase 1 (this commit): workspace, tez-text (tested), tez-core (schema, Store, search, links, alarms, archive, backup/restore, import decoding, seed), tez-app skeleton (sidebar, read-only page view with backlinks, board view with add card).

The workspace builds, tests pass and clippy is clean (checked on macOS arm64, Rust 1.100). First run seeds the sample notebook, board and overdue card as expected.

## Next steps

1. Block editor (Markdown-backed): paragraphs, H1–H3, lists, to-dos, quote, code, links, `[[` suggestion popup (`Store::page_suggestions`), Ctrl+F find/replace.
2. Card detail window (title edit in place, alarm, description, linked pages), drag-and-drop between columns (`Store::move_card`), archive drawer.
3. Alarm timer (`Store::next_alarm_at`) + Windows toast; missed-alarms dialog on launch.
4. Ctrl+P palette (`Store::search`, `recent_pages`), tabs, settings screen, export/restore UI, file drop (`tez_core::import`).
5. Light theme, i18n polish, bundled fonts (Inter, Newsreader for the logo), app icon (.ico/.icns).
