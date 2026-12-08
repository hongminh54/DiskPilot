# DiskPilot

DiskPilot is a Windows storage management utility built with Rust, egui, and eframe. It provides a live overview of accessible Windows drives, configurable free-space warning levels, a user-started folder analyzer, a guarded cross-drive Move workflow with optional NTFS junctions, rule-based capacity suggestions, and a local operation history.

## Requirements

- Windows 10 or Windows 11, x64
- Rust stable and Cargo
- A graphics driver that supports the eframe glow renderer

## Build and run

```powershell
cargo run
cargo build --release
```

The release executable is written to `target/release/diskpilot.exe`. `cargo fmt --check`, `cargo check`, and `cargo test` can be used during development.

## Current features

- Lists logical drives that Windows reports and can query for capacity.
- Shows volume label, drive type, total, used, and free space.
- Marks low-free-space drives using configurable warning and critical thresholds.
- Reads drive details on a worker thread so drive enumeration does not block the interface.
- Scans only a folder selected or entered by the user, with live progress and cancellation.
- Reports largest child folders, the 100 largest files, and aggregate sizes by file extension.
- Skips symbolic links, junctions, and inaccessible items, and does not open file contents.
- Builds a relocation plan with path, destination, and free-space checks before asking for confirmation.
- Copies files to a new destination without overwriting, verifies SHA-256 content, then removes matching source files.
- Optionally leaves an NTFS junction at the original folder path after a verified move, so applications keep finding the data under the old path.
- Inspects any folder and removes a DiskPilot-created junction while keeping the data at its target.
- Watches the free space of the drives your rules read from, on a background worker that only queries volume capacity.
- Suggests moves only for folders you listed as rules, and only after checking that both folders exist, that the target name is free, that the drives differ, and that the destination keeps its reserve.
- Prepares a selected suggestion in Smart Relocation, where the plan is measured and you confirm before anything changes.
- Lists disposable files in the current user's Temp folder (`.tmp`, `.temp`, `tmp*`, older than a chosen number of days) with real sizes, and moves only the selected ones to the Recycle Bin.
- Keeps an operation history of scans, moves, junction removals, cleanups, and capacity alerts in `activity.toml`, with filters, search, and a table view.
- Stores settings in the current user's application configuration directory as `settings.toml`.
- Offers Dark, Light, and Match Windows appearance modes from one palette, and stores the choice.
- Uses Segoe UI when the Windows font folder provides it, otherwise the bundled interface font.
- Draws every icon from vector lines in code, so no icon font or image asset is shipped.
- Keeps all colors, spacing, and text sizes in one design-token module used by every page.
- Schedules no repeated repaints while idle; the fast poll runs only while a task is in flight.
- Writes diagnostic logs to standard error; set `RUST_LOG=debug` for more detail.

## Data safety and current limits

The analyzer and dashboard only read metadata. Smart Relocation supports an explicitly selected folder on a different fixed or removable local drive. It refuses existing destinations, system/application/app-data paths, links, named alternate streams, and special/read-only files. It copies without overwriting and verifies file hashes before deleting source files. If a task stops during copying, the original stays in place and a partial destination may remain. During source cleanup it rechecks each file while holding handles that deny concurrent writes; if anything changed or is locked, cleanup stops. Cross-drive files and folders inherit permissions from the destination folder, and custom source ACLs are not preserved, matching Windows' normal cross-volume copy behavior. No administrator rights are requested.

For **Move + Junction**, both the source and destination volumes must be NTFS or ReFS and the destination must be a fixed drive, because a junction stores one absolute drive path. The link is created only after every file is copied and hash-verified: the verified source folder is first renamed to a staging name beside it, the junction is created at the original path, and only then are the staged originals deleted file by file after another hash comparison. If the junction cannot be created, the folder is renamed back and nothing is deleted. If deletion stops partway, the junction is already live and the remaining originals stay in the staging folder, whose path is reported. Junction removal takes a path that is confirmed to be a mount-point reparse point and calls `RemoveDirectoryW` on that path only, so the target folder and its data are never traversed or deleted; a normal folder is refused.

Automation is suggestion-only. Watching is off until you turn it on, and the worker only calls volume capacity APIs — it never enumerates files, so a check costs a few system calls per interval. A rule must name both an existing source folder and an existing destination folder on another drive, and DiskPilot skips a rule when the destination already holds a folder with the same name, when the destination drive is missing, or when its free space is at or below the destination reserve. Choosing **Prepare move** only loads the pair into Smart Relocation; the folder is measured, validated, and shown in a plan, and the move still requires your explicit confirmation. DiskPilot never deletes files automatically and never expands a rule beyond the folders you listed.

Each scan, move, junction removal, and capacity alert is appended to `activity.toml` in the same configuration folder, newest entries kept up to 300. The history stores paths, sizes, counts, and outcome text only — never file contents. Clearing it changes no files.

Safe Cleanup is bounded in three ways. The folder it may clean is resolved with `GetTempPathW`, canonicalized, and then refused if it lies inside `WINDIR`, `SystemRoot`, `ProgramFiles`, `ProgramFiles(x86)`, or `ProgramData`, or if it is a drive root. The listing only covers top-level files there, plus files under `%TEMP%\DiskPilot` up to three levels deep; other sub-folders are never walked, so an application's working directory is not offered. A name qualifies only when it ends in `.tmp` or `.temp` or starts with `tmp`, and `~$` owner files are always excluded; links and reparse points are skipped, files whose timestamp cannot be read are treated as not provably old, and the list stops at 4000 entries. Nothing is removed until you select files and confirm.

Removal uses `SHFileOperationW` with `FOF_ALLOWUNDO`, `FOF_SILENT`, `FOF_NO_CONFIRMATION`, `FOF_NO_ERROR_UI`, and `FOF_NORECURSEREPARSE`, in batches of 64 with a per-file retry so failures are named. DiskPilot then checks that each path is really gone before counting it, and a file that changed since the scan (or is no longer inside the reviewed folder) is refused rather than deleted. Windows normally puts those files in the Recycle Bin, where you can restore them; if that drive has the Recycle Bin switched off, Windows frees the space immediately instead, and DiskPilot reports the file as removed either way. Registry cleaning, Windows Update and WinSxS removal, and any whole-drive sweep are deliberately not implemented.

DiskPilot will only enable data-changing features when their path validation, conflict handling, cancellation, and verification are implemented. It will not claim rollback unless a real recovery mechanism is available.

## Using the pages

1. **Dashboard** — read each drive's capacity and refresh it on demand. Colors follow the percentage thresholds on the Settings page.
2. **Storage Analyzer** — pick one folder and scan it. Results list the largest child folders, the largest files, and totals by extension; the scan can be cancelled at any time.
3. **Smart Relocation** — enter a source folder and a destination parent, choose **Move only** or **Move + Junction**, and build the plan. Review the measured size and the resulting free space, then confirm.
4. **Junction tools** (bottom of Smart Relocation) — inspect a path to see whether it is a junction and where it points, or remove the link. Removal never touches the target data.
5. **Automation** — add rules that pair a managed source folder with a destination folder, set the free-space thresholds and the destination reserve, then **Check now** or enable the watcher. Each suggestion offers **Prepare move**, which fills in Smart Relocation for you.
6. **Safe Cleanup** — set how old a temp file must be, run the scan, tick the files to remove, and confirm. They go to the Recycle Bin, so undo means restoring them there.
7. **Activity Log** — review past scans, moves, junction removals, cleanups, and capacity alerts in a filterable table, or search a path.
8. **Settings** — choose Dark, Light, or Match Windows, and set the Dashboard warning and critical percentages.

## Interface layout

`src/ui/` holds the design system and nothing else: `tokens.rs` (colors, spacing, type sizes),
`theme.rs` (Dark, Light, and System resolution plus the egui style built from those tokens),
`icons.rs` (the vector line glyphs), and `components.rs` (page headers, banners, status badges,
capacity bars and cards, path fields, buttons, and the confirmation dialog). Pages stay in
`src/app.rs` and compose those pieces, so a color or spacing change lands everywhere at once.
System appearance is read from the Windows `AppsUseLightTheme` setting and re-checked about every
30 seconds while the window is open.

## Project layout

```
src/
├── main.rs        window setup, font install, module wiring
├── app.rs         application state and page rendering
├── config.rs      settings, thresholds, automation rules
├── activity.rs    local operation history
├── automation.rs  capacity watching and rule suggestions
├── cleanup.rs     temp-file listing and Recycle Bin removal
├── storage.rs     drive and volume queries
├── scanner.rs     folder analysis
├── relocation.rs  move planning, execution, junction workflow
├── junction.rs    NTFS junction create, classify, remove
└── ui/            design tokens, theme, icons, shared components
```

## Troubleshooting

- If a drive is missing, confirm that Windows assigned it a drive letter and that the current account can query it.
- If settings cannot be saved, check that the current user's application configuration folder is writable.
- Set `RUST_LOG=debug` in PowerShell before launching to see diagnostic messages.
- If an application stops finding its data after a Move + Junction, open Smart Relocation → Junction tools, inspect the original path, and confirm the junction still points at a folder that exists. Recreate the junction by moving again, or remove it and copy the data back.
- If a moved folder reports a staged folder path in its error message, the junction is already working; review that staged folder and delete it once you confirm the destination holds the data.
- If Automation lists no suggestions, check that a rule is enabled, that its source and destination folders still exist, and that the source drive is actually below the threshold you set. Blocked rules show the reason under the suggestions.
- If the history page says it could not be read or saved, check that the DiskPilot configuration folder is writable; the app keeps working and only loses stored history.
- If Safe Cleanup lists nothing, lower the age limit or check that files in `%TEMP%` really are older than it; folders, documents, and `~$` files are never listed on purpose.
- If a cleanup run reports a file could not be removed, it is still in place. Close the program using it and scan again; files already moved are listed as recycled.
- If Match Windows does not follow an appearance change, wait about 30 seconds or reopen the window; DiskPilot re-reads the setting on a timer instead of running a background listener. Choose Dark or Light to pin it.
- Run `cargo check` to identify Rust or dependency build problems.

## Uninstall

Close DiskPilot and delete `diskpilot.exe` (or remove the build directory if running from source). To remove preferences and history, delete `settings.toml` and `activity.toml` from the current user's DiskPilot configuration directory. DiskPilot does not create background services, scheduled tasks, or start-on-boot entries; the capacity watcher exists only while the window is open. Files you moved with Safe Cleanup stay in the Recycle Bin until you empty it. Any NTFS junction it created keeps working after uninstall and is only removed by Smart Relocation → Junction tools, or manually with `rmdir` on the junction path, which leaves the moved data in place.

## License

MIT
