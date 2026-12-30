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
  <a href="#building-from-source">Build from source</a> ·
  <a href="https://github.com/eroberer/tez-notes/blob/main/CODE_SIGNING.md">Code signing</a>
</p>

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/notes-dark-2720.webp"><img src="docs/screenshots/notes-2720.webp" alt="Tez showing a page with a checklist, attachments and backlinks" width="900"></picture></p>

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
- Link pages with `[[`, click a link to open that page, and see every page that links back
- Find and replace in a page (`Ctrl+F`)

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/board-dark-2720.webp"><img src="docs/screenshots/board-2720.webp" alt="A kanban board in Tez" width="900"></picture>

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

Get the latest version from the [Releases page](https://github.com/eroberer/tez-notes/releases/latest). Releases are currently **unsigned**; see [Code signing](https://github.com/eroberer/tez-notes/blob/main/CODE_SIGNING.md) for how to check a download.

| Platform | File |
| --- | --- |
| Windows 10 and 11 (64-bit) | `tez-<version>-windows-x64.zip` |
| Windows, for IT teams (SCCM) | `tez-<version>-windows-x64.msi` |
| macOS 12+ on Apple Silicon | `tez-<version>-macos-arm64.zip` |

**Windows:** unzip and run `tez.exe`. The zip needs no installer and no admin rights. On the first launch:

- If Windows blocks the downloaded zip, right-click it, open **Properties**, tick **Unblock**, then unzip it. Or run `Unblock-File .\tez-*.zip` in PowerShell.
- If SmartScreen shows a warning, choose **More info**, then **Run anyway**.
- If company policy (AppLocker or WDAC) blocks Tez, your IT team can allow it with a file hash rule, or you can [build Tez from source](#building-from-source).

**Windows, company-wide:** the MSI installs Tez for all users into `Program Files` and needs admin rights. Silent install, upgrades, detection rules and signing with your own certificate are described in the [SCCM guide](https://github.com/eroberer/tez-notes/blob/main/docs-it/SCCM.md) (Turkish). Uninstalling never deletes notes.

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

If you'd rather not run a downloaded `.exe`, or your IT team wants to build and check it themselves, you can build Tez from the source code. The result is the same program the release zips contain.

### Windows

1. Install **Visual Studio Build Tools** (free) and select the **Desktop development with C++** workload.
2. Install **Rust** from [rustup.rs](https://rustup.rs/) (`rustup-init.exe`, default options). Rust 1.89 or newer is needed; the latest stable is recommended.
3. Get the source code of a release: either download **Source code (zip)** from the [Releases page](https://github.com/eroberer/tez-notes/releases/latest) and unzip it, or use git:

   ```powershell
   git clone https://github.com/eroberer/tez-notes.git
   cd tez-notes
   git checkout v1.0.26
   ```

4. Build it from a terminal (PowerShell) in that folder:

   ```powershell
   cargo build --release
   ```

   The first build downloads the dependencies and takes a few minutes.

5. The program is `target\release\tez.exe`. It is a single self-contained file (fonts and icons are built in, and the C runtime is linked statically), so you can copy it anywhere and run it.

To run the tests as well:

```powershell
cargo test --release --workspace
```

### macOS (Apple Silicon)

Install Xcode (it provides the Metal shader compiler) and Rust, then:

```sh
git clone https://github.com/eroberer/tez-notes.git
cd tez-notes
cargo run --release
```

With only the Xcode command line tools, add `--features tez-app/runtime-shaders` to the cargo command; shaders are then compiled when the app starts.

### Building on a computer without internet

Cargo downloads dependencies during the first build. To build on an offline machine, gather everything on a connected one first:

1. On the connected computer, in the source folder:

   ```sh
   cargo vendor vendor >> .cargo/config.toml
   ```

   This copies every dependency into a `vendor` folder and tells Cargo to use it.

2. Copy the whole source folder to the offline computer. Install Rust there with the standalone installer from [Other Rust installation methods](https://forge.rust-lang.org/infra/other-installation-methods.html) (the `.msi` for `x86_64-pc-windows-msvc`), plus Visual Studio Build Tools as above.

3. Build without network access:

   ```sh
   cargo build --release --offline
   ```

## Releases

Releases are built automatically by GitHub Actions. Pushing a version tag builds both platforms and attaches the zip files and the MSI to a new release:

```sh
git tag v1.0.26
git push origin v1.0.26
```

See [`.github/workflows/release.yml`](.github/workflows/release.yml).

## Tech stack

| Layer | Choice |
| --- | --- |
| UI | Rust, [GPUI](https://www.gpui.rs/) |
| Storage | SQLite (WAL mode, bundled) with FTS5 full-text search |
| Editor | Own Markdown block editor and code highlighter (`crates/tez-text`, no dependencies) |
| Translations | Built-in English and Turkish tables |

## Contributing

Issues and ideas are welcome. Please open an issue before starting work on a large change so we can agree on the approach first.

## License

Tez is released under the [MIT License](LICENSE). Bundled fonts (Inter, JetBrains Mono, Newsreader) are under the SIL Open Font License; their license texts ship in the `fonts` folder of each release.

The licenses of everything built into Tez (fonts and Rust crates) are in [`THIRD_PARTY_LICENSES.txt`](crates/tez-app/assets/THIRD_PARTY_LICENSES.txt), which ships in each release and shows in the app under **Settings → About → License**.
