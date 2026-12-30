# Changelog

All notable changes to Clickzy (Claude Projects Menu until 1.7.1) are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.9.0] — 2026-12-30

### Added

- **An icon for each project** (Settings, Projects): choose a PNG or ICO file. It is shown on the terminal tab,
  and in the menu instead of the colored dot. Projects without one look as before.
  Suggested by [@fmaaakcode](https://github.com/fmaaakcode) in #1.

### Removed

- The choice **A new window** under **Open the tab in** (Settings, General). The project could still open as a tab
  in a window that was already open. If you had chosen it, Windows Terminal now decides.

## [1.8.0] — 2026-12-29

### Changed

- The tool has a new name and logo: **Clickzy**. It was called Claude Projects Menu. Your settings,
  colors and tools stay as they are.
- The color of buttons and marks in Settings matches the new logo.

### Fixed

- The update check follows the project if its address on GitHub changes.

## [1.7.1] — 2026-12-29

### Changed

- The maker's name is now BuZyad Labs (it was Buzyacode). Updates keep working as before.

### Fixed

- The Settings window shows the tool's own icon.

## [1.7.0] — 2026-12-29

### Fixed

- The icons in the menu are sharp at every screen scaling, and the gear, folder, terminal and
  arrow are redrawn. Before, Windows shrank one larger image, which blurred it.

### Removed

- Settings > Colors > Icon quality. The right size is now used by itself.

## [1.6.0] — 2026-12-29

### Added

- **Tools**: your own commands in the menu, such as checking the connection. Each opens in its own
  terminal tab that stays open. Add, order and hide them in Settings > Tools, or start from an example.

### Changed

- The menu is shorter. It lists up to 8 projects (kept at the top, then recent); the rest are under
  **Other projects**. With 8 projects or fewer, all are listed directly.
- The menu appears at once even if a project is on a drive that does not answer.

### Removed

- Settings > General > Menu name. Windows now shows the tool's own name, Claude Projects.

## [1.5.0] — 2026-12-28

### Added

- The menu and Settings > About say when a newer version is available and open its download
  page. The tool asks GitHub once a day, after a project is opened. This can be turned off,
  sends nothing about you or your projects, and never installs anything by itself.

### Changed

- Releases are built, tested, signed and published by GitHub, from the public source code.
- New signing key, so Windows asks for your approval once more during this update.

## [1.4.0] — 2026-12-28

### Added

- One-file installer, `ClaudeProjectsMenu-vX.Y.Z-Setup.exe`: double-click to install,
  update or remove. It replaces the ZIP and PowerShell steps for users.

### Fixed

- The programs no longer need the Visual C++ runtime, which a new computer may lack.
- Recent projects were at the top of the menu, but nothing set them apart: Windows 11
  draws no separator lines inside a submenu. Each group now has a title.

## [1.3.0] — 2026-12-28

### Security

- New signing key, kept in the Windows certificate store and not exportable. The
  old key sat in a file whose password was in the scripts. The installers trust the
  new certificate and stop trusting the old one.
- The certificate is added to `LocalMachine\TrustedPeople` only, no longer to `Root`.
- Packages carry a time stamp, so they stay valid after the certificate expires.
- Claude folders found by scanning drives are used only if each session folder and
  project folder has a trusted owner. PowerShell is started by its full path.

### Added

- A command to run when a project opens: one for all projects, or one per project.
- Recently used projects at the top of the menu (0 to 10, default 5), and projects
  that can be kept at the top or hidden.
- Folders can be added by hand on the new Projects page.
- A message explains why a project did not open; errors are kept in `errors.txt`.

### Changed

- New Settings window: General, Projects, Colors, About, in plain English, with a
  "?" explanation beside the options.
- Each project keeps its own color; colors repeat only when the list runs out.
  Projects with the same folder name also show the parent folder.
- Windows Terminal's `settings.json` is no longer rewritten when a project opens;
  only its modification time changes.
- Settings are saved in one step, and a damaged settings file is kept as a copy.

### Removed

- Options that did nothing (`open_here`, `mark_stale`) and the Discovery, Overrides
  and Preview pages. Existing overrides are carried over.

## [1.2.0] — 2026-12-28

### Security

- Project paths now come from the `cwd` recorded in Claude's session files.
  Decoding the folder name is only a fallback, and it follows only folders owned
  by the current user, Administrators or SYSTEM, so another local user can no
  longer redirect or hide a menu entry by planting a look-alike folder.
- Auto-detection reads `CLAUDE_CONFIG_DIR` first and accepts
  `<drive>:\Claude\.claude` only with a trusted owner at every level.
- Name decoding caches folder listings and has a fixed work budget, so a huge
  folder can no longer stall the menu or the Settings preview.
- Updated `quick-xml`, `url`, `webbrowser` and five other transitive crates;
  `cargo audit` reports no known vulnerabilities.

### Added

- Settings, General: "Remove old tab profiles" deletes the saved Windows
  Terminal tab profiles of projects whose folder no longer exists. Folders on a
  drive that is not connected are left alone.
- Menu icons for any color or size chosen in Settings are drawn automatically;
  `scripts/gen-icons.ps1` no longer has to be run by hand.
- The launcher has an icon and version details in Task Manager.
- Settings shows Arabic text and symbols, using Windows' own fonts.

### Fixed

- `install.ps1 -Force` no longer deletes the user's settings. They are saved
  before the old package is removed and restored afterwards, even if the install
  is interrupted and run again.
- The launcher is now really started with the BREAKAWAY policy. A wrong attribute
  number made that call fail every time, and the fallback hid it.
- Folders under the Windows temp folder, where tools run short test sessions, no
  longer appear as projects.
- Typing certain non-English text in a color field no longer crashes Settings.
- The color picker shows and saves the exact color; it used to be lighter than the
  hex value next to it.
- Settings, About shows the real version instead of "1.0.0".
- The path field in Settings, Overrides is wide enough to read.
- Projects whose path contains characters other than letters, digits and spaces
  (for example `site.v2 draft`) were missing from the menu.
- Windows can no longer unload the menu's DLL while one of its objects is still in
  use, which could have crashed the process hosting the menu. No crash was seen.

- The installer and uninstaller in the redistributable ZIP now run in Windows
  PowerShell 5.1 ("Run with PowerShell"). In the 1.1.1 ZIP both stopped with
  parse errors, because the files had no UTF-8 BOM.

### Changed

- Updated `eframe` 0.28 → 0.38 (Arabic letters now join; a line with several
  Arabic words is still laid out left to right) and `windows` 0.58 → 0.101.
- The "System" theme follows Windows while Settings is open.
- A project with no session file, in a folder owned by another account (for
  example from an older Windows install), is no longer listed automatically.
  Add it under Settings, Overrides, with an explicit path.

---

## [1.1.1] — 2026-04-20

### Fixed

- **Critical follow-up to 1.1.0:** tabs still opened uncolored/untitled after
  1.1.0 because the fragment JSON set BOTH `updates` and `guid` to the same
  value. Per Microsoft's
  [fragment schema](https://learn.microsoft.com/en-us/windows/terminal/json-fragment-extensions),
  these keys are mutually exclusive directives: `updates` merges into an
  *existing* profile by GUID; `guid` registers a *new* profile. With both
  set, WT looked for a pre-existing profile with our GUID, failed to find
  one, and silently skipped the fragment — leaving `wt.exe --profile {guid}`
  to fall back to the default profile.

  Fix: emit `guid` only. `src/logic/wt_fragment.rs::build_fragment_json`
  dropped the `updates` line; the unit test now asserts that the rendered
  JSON does NOT contain `"updates"`.

### Verified

- `cargo test --lib --release`: 38/38 passing (tightened
  `fragment_json_contains_required_fields` to assert `guid` presence and
  `updates` absence).
- Standalone launcher test: rendered JSON has `guid` only; no `updates` key.

---

## [1.1.0] — 2026-04-20

### Fixed

- **Critical:** tabs opened colorless and untitled after installing v1.0.0.
  The shell-extension DLL runs with MSIX package identity; its writes to
  `%LOCALAPPDATA%\Microsoft\Windows Terminal\Fragments\ClaudeProjects\` were
  being silently redirected to the per-package `LocalCache` path, so Windows
  Terminal never saw our profile fragments and `wt.exe --profile {guid}`
  silently fell back to the default profile. See the redirect table in
  [Microsoft's MSIX docs](https://learn.microsoft.com/en-us/windows/msix/desktop/desktop-to-uwp-behind-the-scenes#appdata-operations-on-windows-10-version-1903-and-later)
  for why this happens.

### Added

- **`launcher/` crate** — a small (~220 KB) unpackaged helper binary
  (`claude-projects-menu-launcher.exe`) that lives inside the MSIX package but
  is spawned *outside* the package container via
  `PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY =
  PROCESS_CREATION_DESKTOP_APP_BREAKAWAY_ENABLE_PROCESS_TREE`. That attribute
  is Microsoft's documented way (see
  [UpdateProcThreadAttribute](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-updateprocthreadattribute))
  to spawn a non-packaged child from a packaged parent on Windows 10 2004+.
  The launcher writes the WT fragment to the **real** path (no redirection),
  touches `settings.json` to trigger WT's mtime watcher, then invokes
  `wt.exe new-tab --profile {guid}`.
- `spawn_breakaway()` in `src/logic/terminal.rs` — builds a proc-thread
  attribute list, calls `CreateProcessW` with `EXTENDED_STARTUPINFO_PRESENT`,
  handles cleanup.
- Four cmdline-quoting tests (`quoting_*`) covering backslash-before-quote
  doubling and trailing-backslash rules per
  [Microsoft's argv parsing spec](https://learn.microsoft.com/en-us/cpp/c-runtime-library/parsing-cpp-command-line-arguments).
- `doc/architecture.md` — snapshot of the component topology and data flow.

### Changed

- `src/logic/terminal.rs` was rewritten. `open_tab_for_project` and
  `open_here` no longer write fragments inline — they build an argv and
  spawn the launcher. A plain-`Command::spawn` fallback kicks in if BREAKAWAY
  fails so a tab still opens at the right folder (without title/color).
- `src/logic/wt_fragment.rs` — removed the `LAST_PROJECT_PATHS` mutex-backed
  static (`set_known_projects` / `known_projects`). These were used by the
  DLL-side `Invoke` for orphan cleanup; both responsibilities moved out of
  the hot path. `cleanup_orphans` kept for a future Settings-UI sweep.
- `src/commands/enumerator.rs` — dropped the `wt_fragment::set_known_projects`
  call (no longer needed).
- `scripts/build.ps1` — 5 steps → 6, adds `cargo build -p launcher --release`
  and copies the launcher EXE into the MSIX staging folder.
- `scripts/install.ps1` — MSIX filename and package family bumped to 1.1.0.
- `Cargo.toml` — added `launcher` to `[workspace].members`; added
  `Win32_Security` + `Win32_System_Threading` to the `windows` crate features
  for `CreateProcessW` + proc-thread-attribute APIs.
- `package/AppxManifest.xml` — version bumped to `1.1.0.0`. No capability
  changes; the BREAKAWAY attribute is a runtime API, not a manifest opt-in.

### Ruled out (kept here so future-me doesn't re-try)

- **`desktop6:FileSystemWriteVirtualization Disabled="true"`** — requires
  the `unvirtualizedResources` [restricted capability](https://learn.microsoft.com/en-us/uwp/schemas/appxpackage/uapmanifestschema/element-desktop6-filesystemwritevirtualization),
  which is Microsoft-Store-only. Sideloaded install fails with "Cannot open
  app package".
- **`uap10:RuntimeBehavior="win32App"`** — affects the packaged EXE's
  activation behavior, not the shell-extension DLL loaded via COM from Shell.
  Does not disable AppData redirection for the DLL's writes.
- **Drop fragments entirely, pass `--title --tabColor` on `wt.exe` CLI** —
  title gets dropped on any WT settings reload
  ([microsoft/terminal#19493](https://github.com/microsoft/terminal/issues/19493)).
  Non-future-proof; user explicitly asked for a permanent fix.
- **`desktop6:ExtensionWindowsTerminal` AppExtension pointing at static
  Public fragments** — only works for ship-time constants; our fragments are
  dynamic per project, so they need runtime writes.

---

## [1.0.0] — 2026-04-19

Initial release. Full rewrite from the v0.1 PowerShell / Registry tool to a
native Rust MSIX package.

### Added

- Rust shell-extension DLL (`claude_projects_menu.dll`, ~360 KB) implementing
  `IExplorerCommand` with a cascading "Claude Projects" submenu.
- Discovery of every project tracked by Claude Code (`.claude/projects/`),
  including BFS path decoding of Claude's folder-name encoding.
- Auto-excludes `$HOME`, drive roots, and standard user subfolders.
- Deterministic color-from-name assignment (FNV-1a 32-bit) with
  configurable palette and per-project overrides.
- egui-based Settings UI (6 tabs) with Claude dark/light theme.
- MSIX packaging pipeline (build + self-signed cert + trust + install).
- Windows Terminal fragment-based profiles to keep tab titles stable across
  OSC title writes from apps like Claude Code.
- 25 + 4 library unit tests + 1 live integration test.

### Known issues at ship time

- On live install the fragment write was silently redirected into the
  package's `LocalCache` by MSIX's AppData virtualization — tabs opened
  untitled and colorless. Fixed in 1.1.0 via the launcher + BREAKAWAY
  architecture.
