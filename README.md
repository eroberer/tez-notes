<p align="center">
  <img src="docs/favicon-192.png" width="96" height="96" alt="Tez logo">
</p>

<h1 align="center"><em>tez.</em></h1>

<p align="center">
  Notes and boards, instantly.<br>
  A fast, native, offline notes app with a built-in kanban board for Windows and macOS.
</p>

<p align="center">
  <a href="https://github.com/eroberer/tez-notes/releases/latest"><b>Download</b></a> ·
  <a href="https://eroberer.github.io/tez-notes/">Website</a> ·
  <a href="#building-from-source">Build from source</a>
</p>

<p align="center"><img src="docs/screenshots/notes.png" alt="Tez showing a page with a checklist, attachments and backlinks" width="900"></p>

---

> **Status:** early development. The first release (v1) is being built. Expect breaking changes until 1.0.

## Why Tez?

Most modern note apps are web pages wrapped in a browser. They take seconds to open, use hundreds of megabytes of memory, and often want your notes in someone else's cloud.

Tez takes the opposite approach:

- **Native and fast.** Written in Rust and drawn on the GPU with [GPUI](https://www.gpui.rs/), the UI framework behind the Zed editor. No Electron, no web view.
- **Yours, and only yours.** Everything is stored in a single file on your computer. Tez never connects to the internet: no accounts, no sync, no telemetry.
- **Notes and tasks in one place.** Write in notebooks, plan on kanban boards, and link the two together.
- **Built for work computers.** No admin rights needed to install, works fully offline, and keeps your data in your Documents folder.

Tez was made with one kind of machine in mind: the work computer behind a strict firewall, the laptop on a network that blocks most of the web, the PC that rarely sees the internet at all. Everything it needs, fonts included, is inside the download. Copy the zip over on a USB stick, unzip it, and it works exactly as it does anywhere else.

*Tez* means "quick" in old Turkish.

## Features

**Notes**
- Notebooks with pages, pinned items at the top
- Block editor: headings, lists, to-dos, quotes, code blocks with syntax highlighting, images
- Markdown shortcuts (`#`, `-`, `[]`, `**`)
- Paste from OneNote, Word and Outlook with formatting kept
- Link pages with `[[` and see every page that links back
- Find and replace in a page (`Ctrl+F`)

<img src="docs/screenshots/board.png" alt="A kanban board in Tez" width="900">

**Boards**
- Kanban boards with `To Do`, `In Progress` and `Done` columns, all renameable
- Cards with a short description, an alarm and links to one or more pages
- Archive with restore

**Everything else**
- Search everything with `Ctrl+P`, with Turkish-aware matching
- Drop files onto a page: `.md` and `.txt` become pages, everything else becomes an attachment
- Desktop notifications for card alarms, and a list of anything you missed while Tez was closed
- Tabs, dark and light themes, English and Turkish interface
- Daily automatic backups, one-click export of everything to a single `.zip`, and restore on a new computer

## Download

Get the latest version from the [Releases page](https://github.com/eroberer/tez-notes/releases/latest).

| Platform | File |
| --- | --- |
| Windows 10 and 11 (64-bit) | `tez-<version>-windows-x64.zip` |
| macOS 12+ on Apple Silicon | `tez-<version>-macos-arm64.zip` |

**Windows:** unzip and run `tez.exe`. No installer and no admin rights needed.

**macOS:** unzip and move `Tez.app` to Applications. Until the app is signed, macOS may block the first launch. In that case, right-click `Tez.app` and choose **Open**.

## Where your data lives

| What | Default location |
| --- | --- |
| Database | `Documents/tez/notes/tez.db` |
| Attachments | `Documents/tez/attachments` |
| Backups | `Documents/tez/backups` |

All three can be changed in **Settings**. To move to a new computer, use **Settings → Export everything as zip**, then **Restore from zip** on the new machine.

> If your Documents folder is synced by OneDrive or iCloud, Tez will suggest keeping the database in a local folder. Live database files and sync services don't mix well.

## Building from source

Requirements:

- [Rust](https://rustup.rs/) 1.89 or newer (latest stable recommended)
- **Windows:** Visual Studio Build Tools with the "Desktop development with C++" workload
- **macOS:** Xcode (it provides the Metal shader compiler). With only the command line tools, add `--features tez-app/runtime-shaders` to the cargo command; shaders are then compiled when the app starts.

```sh
git clone https://github.com/eroberer/tez-notes.git
cd tez-notes
cargo run --release
```

## Releases

Releases are built automatically by GitHub Actions. Pushing a version tag builds both platforms and attaches the zip files to a new release:

```sh
git tag v1.0.25
git push origin v1.0.25
```

See [`.github/workflows/release.yml`](.github/workflows/release.yml).

## Tech stack

| Layer | Choice |
| --- | --- |
| UI | Rust, GPUI, gpui-component |
| Storage | SQLite (WAL mode) with FTS5 full-text search |
| Text | ropey, tree-sitter |
| Translations | Fluent |

## Contributing

Issues and ideas are welcome. Please open an issue before starting work on a large change so we can agree on the approach first.

## License

Tez is released under the [MIT License](LICENSE). Bundled fonts (Inter, JetBrains Mono, Newsreader) are under the SIL Open Font License; their license texts ship in the `fonts` folder of each release.
