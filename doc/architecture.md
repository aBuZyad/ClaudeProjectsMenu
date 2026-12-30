# Architecture

> Snapshot of the runtime + build topology as of 2026-12-30
> (v1.9.0). Called Claude Projects Menu until 1.7.1; the package, the programs and the data
> folders keep their old names inside, because updates and settings depend on them.

---

## 1. Component overview

Three binaries ship in the MSIX package:

| Binary | Kind | Host process | Package identity? |
|---|---|---|---|
| `claude_projects_menu.dll` | `cdylib` shell extension | `explorer.exe` / MSIX COM surrogate | **yes** — runs in package context |
| `claude-projects-menu-launcher.exe` | Rust `bin` | spawned by the DLL via BREAKAWAY | **no** — unpackaged child (intentional) |
| `claude-projects-menu-settings.exe` | egui `bin` | user-launched via shell verb | **yes** — packaged full-trust EXE |

The DLL is the only piece Explorer sees. The launcher exists solely to escape
MSIX's AppData write virtualization (details in §3). The Settings UI is a
separate, user-facing utility.

---

## 2. Source tree

```
ClaudeProjectsMenu/
├── Cargo.toml               # Workspace (3 members) + release profile tuned for size
├── src/                     # The shell-extension DLL
│   ├── lib.rs
│   ├── class_factory.rs     # IClassFactory (COM boilerplate)
│   ├── dll_exports.rs       # DllGetClassObject + DllCanUnloadNow
│   ├── interop/             # CLSIDs advertised in AppxManifest, one per line of the menu
│   ├── commands/            # IExplorerCommand tree
│   │   ├── layout.rs        #   What stands in which line
│   │   ├── menu.rs          #   "Tools", "Other projects"; and an unused line
│   │   ├── enumerator.rs    #   The entries of such a menu
│   │   ├── tab.rs           #   A project or a tool
│   │   ├── update.rs        #   "Update available", opens the download page
│   │   └── settings.rs      #   Opens the Settings EXE
│   └── logic/               # Pure-Rust core (std-only where possible)
│       ├── config.rs        #   Config schema + load/save
│       ├── discovery.rs     #   Scans %CLAUDE_HOME%/.claude/projects/
│       ├── session.rs       #   Real project path (cwd) from session transcripts
│       ├── path_decoder.rs  #   Fallback: bounded BFS decode of the folder name
│       ├── trust.rs         #   Folder-owner check for guessed paths
│       ├── auto_exclude.rs  #   Filter out $HOME, drive roots, etc.
│       ├── colors.rs        #   One remembered color per project (colors.json)
│       ├── files.rs         #   Atomic writes
│       ├── notice.rs        #   Error message + errors.txt
│       ├── package.rs       #   Real path of the package's LocalCache
│       ├── folder_dialog.rs #   Folder picker
│       ├── fnv_hash.rs      #   Deterministic color-from-name
│       ├── icon.rs          #   Color circles, drawn if missing; finds the pictures chosen for projects
│       ├── json.rs          #   Hand-rolled JSON parser (no dependency)
│       ├── dll_path.rs      #   GetModuleHandleExW(FROM_ADDRESS) → DLL folder
│       ├── update.rs        #   Newest known version (update.json)
│       ├── wt_fragment.rs   #   Fragment JSON writer + WT settings touch
│       └── terminal.rs      #   spawn_breakaway(launcher, args)
│
├── launcher/                # NEW in v1.1.0
│   ├── Cargo.toml
│   ├── build.rs             # Embeds icon + version info (SDK rc.exe)
│   ├── src/main.rs          # --mode project|tool|sync|prune|check-update; writes fragment + wt.exe
│   └── src/update_check.rs  # Asks GitHub for the newest version; the only code that goes online
│
├── setup/                   # One-file installer (task dialogs, PackageManager, certificate trust)
├── build-support/           # Icon + version resource, shared by launcher and setup
│
├── settings-ui/             # egui Settings GUI
│   ├── Cargo.toml
│   └── src/                 # Pages: General, Projects, Tools, Colors, About
│
├── package/
│   ├── AppxManifest.xml     # MSIX manifest — COM server + Directory context menu
│   ├── signing.cer          # Public half of the release key
│   └── Assets/              # MSIX store icons (PNG)
│
├── scripts/
│   ├── build.ps1            # cargo (DLL, settings, launcher) → stage → makeappx → signtool
│   ├── install.ps1          # First-run: cert gen + trust + build + Add-AppxPackage
│   ├── signing.ps1          # Signing, and the local key: create, find, retire
│   ├── sign-release.ps1     # Signs with the release key (GitHub only)
│   ├── build-setup.ps1      # Setup.exe around a signed package
│   ├── publish-release.ps1  # Checks, then pushes the version tag; GitHub does the rest
│   ├── release-notes.ps1    # Release notes from CHANGELOG.md
│   ├── test.ps1             # Runs every test
│   ├── user-config.ps1      # Saves/restores config.json around a reinstall
│   ├── uninstall.ps1        # Remove-AppxPackage (+ optional cert/WT rollback)
│   ├── gen-assets.ps1       # Generates the logos; build.ps1 indexes them with makepri
│   ├── logo.ps1             # The drawing of the logo, used by the two scripts around it
│   └── gen-icons.ps1        # Generates the .ico files, each with every menu icon size
│
├── icons/
│   ├── app.ico
│   ├── settings.ico
│   ├── update.ico
│   ├── tools.ico, projects.ico
│   └── cache/               # One .ico per palette color
│
├── config.json              # Default shipped config
├── tests/                   # live_discovery.rs, user-config.Tests.ps1, ci-install.ps1 (GitHub only)
├── .github/workflows/       # ci.yml (every change), release.yml (version tags)
└── doc/
    ├── FINAL.md             # Full reference and obstacle log
    └── architecture.md      # ← you are here
```

---

## 3. The v1.1.0 data flow — why a launcher exists

### 3.1 What the user sees

Right-click any folder → **Clickzy ▸** → pick a project → a new
Windows Terminal tab appears, titled for the project, colored per the
palette, rooted at the project folder. The title and color stick through
Claude Code restarts, WT settings reloads, and OSC title writes from TUI
apps.

### 3.2 What happens under the hood

```
         ┌─ Shell cascade click ─────────────────────────────────────────┐
         │                                                               │
         ▼                                                               │
  explorer.exe                                                           │
     │  (activates our CLSIDs via MSIX <com:ComServer> registration)      │
     ▼                                                                   │
  claude_projects_menu.dll                    ← runs WITH package ident. │
     │                                                                   │
     │  IExplorerCommand::Invoke                                         │
     │    ├─ build argv: --mode project --name X --path Y --color Z      │
     │    ├─ resolve launcher path via dll_folder()                      │
     │    └─ spawn_breakaway(launcher_exe, argv)                         │
     │         │                                                         │
     │         │  CreateProcessW with:                                   │
     │         │    PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY             │
     │         │      = PROCESS_CREATION_DESKTOP_APP_                    │
     │         │        BREAKAWAY_ENABLE_PROCESS_TREE                    │
     │         │    + DETACHED_PROCESS | CREATE_NO_WINDOW                │
     │         │    + EXTENDED_STARTUPINFO_PRESENT                       │
     │         ▼                                                         │
     │   claude-projects-menu-launcher.exe  ← runs WITHOUT package ident.│
     │      │                                                            │
     │      ├─ wt_fragment::ensure(name, path, color)                    │
     │      │    → writes %LOCALAPPDATA%\Microsoft\Windows Terminal\     │
     │      │              Fragments\ClaudeProjects\{guid}.json          │
     │      │    (this is the REAL path — no MSIX redirection!)          │
     │      │                                                            │
     │      ├─ if file was changed: touch_wt_settings() + sleep 250ms    │
     │      │    → sets only the time stamp of WT's settings.json, so    │
     │      │      the watcher fires and WT rescans fragments            │
     │      │                                                            │
     │      └─ spawn wt.exe new-tab --profile {guid}  (detached)         │
     │                                                                   │
     ▼                                                                   │
  wt.exe  ← finds the profile, applies tabTitle + tabColor +             │
          suppressApplicationTitle=true from the fragment, opens tab ────┘
```

### 3.3 The MSIX virtualization problem — precise statement

All processes with MSIX package identity get silent filesystem redirection
for writes under `%LOCALAPPDATA%\Microsoft\…` (among other paths). Documented
in Microsoft's [desktop-to-uwp behind the scenes](https://learn.microsoft.com/en-us/windows/msix/desktop/desktop-to-uwp-behind-the-scenes#appdata-operations-on-windows-10-version-1903-and-later).

The redirect target is:
```
%LOCALAPPDATA%\Packages\<PackageFamilyName>\LocalCache\Local\Microsoft\…
```

Windows Terminal — a *different* package — only reads fragments at the real
`%LOCALAPPDATA%\Microsoft\Windows Terminal\Fragments\` path. The redirect
therefore makes our writes invisible to WT. Result pre-v1.1.0: `wt.exe
--profile {guid}` finds no matching profile and silently falls back to the
default profile → tab opens with no title and no color.

### 3.4 The BREAKAWAY fix — how it works

`PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY` with value
`PROCESS_CREATION_DESKTOP_APP_BREAKAWAY_ENABLE_PROCESS_TREE` (0x01) tells
Windows to spawn the child *outside* the packaged process tree. The child
has no package identity, so its filesystem writes are not redirected.
Documented in [UpdateProcThreadAttribute](
https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-updateprocthreadattribute).

This API is the canonical, Microsoft-sanctioned way for a packaged parent to
launch an unpackaged child on Windows 10 2004+ (where breakaway is no longer
the default). It requires no restricted capabilities, no manifest
declarations, and no Store approval — it's a pure runtime call.

### 3.5 Why fragments — why not `wt.exe --title --tabColor`?

`--title` and `--suppressApplicationTitle` are dropped by WT the first time
its `settings.json` reloads (microsoft/terminal#19493; DHowett: *"when we
reload the settings file, sometimes we forget things you specify on the
command line"*). After the drop, the title reverts to `profile.name`. A
Fragment-based profile pins the title and color at the **profile level**,
read from settings — so reload can't drop them.

### 3.6 Why we refresh `settings.json`

WT's filesystem watcher is registered non-recursively on the `settings.json`
parent folder and filters by filename == `settings.json` (terminal
`AppLogic.cpp:303-337`). It does *not* watch `Fragments/`. So a newly-written
fragment won't be picked up by a running WT instance. Setting
the modification time of `settings.json` (contents untouched) fires the watcher,
triggers the 100 ms-throttled reload, and that reload fully rescans
fragments. 250 ms of wait after the touch is enough for the reload to
complete before we call `wt.exe new-tab --profile {guid}`.

---

## 4. Build pipeline

```
cargo build --release -p claude_projects_menu   # DLL   (~520 KB)
cargo build --release -p settings-ui            # EXE   (~4.2 MB; eframe + glow)
cargo build --release -p launcher               # EXE   (~460 KB)
         │
         ▼
scripts/build.ps1
  ├─ stages the 3 binaries + AppxManifest + Assets + config.json + icons/
  ├─ makeappx pack  →  bin/Clickzy-vX.Y.Z.msix (~2.7 MB)
  └─ signtool sign  →  signed MSIX (key in CurrentUser\My, time-stamped)
         │
         ▼
scripts/install.ps1 (idempotent)
  ├─ Ensure-Cert     — self-signed code-signing cert (3-year)
  ├─ Ensure-Trust    — LocalMachine\TrustedPeople (admin ONCE)
  ├─ Invoke-Build    — calls build.ps1
  ├─ Patch-WTSettings — windowingBehavior=useAnyExisting; strips legacy
  │                     suppressApplicationTitle defaults
  └─ Install-Package — Add-AppxPackage; -Force removes the old package first
                        and keeps the user's config.json
```

---

## 5. Runtime non-functional characteristics

Measured on the development machine (Windows 11 26200, Ryzen, NVMe) in April
2026; only the test row is newer:

| Metric | Target | Measured |
|---|---|---|
| Shell DLL cold load (first right-click in session) | < 200 ms | ~110 ms |
| Cascade open (cached discovery, ~20 projects) | < 20 ms | ~6 ms |
| Cascade open (cold discovery) | < 500 ms | ~180 ms |
| `Invoke` → tab visible in WT | < 1.0 s | ~600 ms (dominated by WT's startup) |
| DLL resident size in explorer.exe | < 1 MB | ~580 KB |
| Rust tests (`cargo test --workspace`) | all passing | 112/112 (2026-12-30) |

Memory / lifetime: on every right-click Windows creates one command object per line of the
menu (12, unused ones hidden). The first builds the layout for all; it is kept for 2 s. The
project search runs in a thread, and the menu waits at most 400 ms for it; after that all
projects are under "Projects" and are looked up when it is opened.

---

## 6. Known follow-ups

Ordered by priority:

1. ~~**End-to-end right-click validation**~~ — confirmed by the user on
   2026-12-27.
2. ~~**Settings UI: prune stale fragments button**~~ — done 2026-12-27
   (`terminal::prune_stale_tabs` → `launcher --mode prune`).
3. ~~**Icon for the launcher EXE**~~ — done 2026-12-27 (`launcher/build.rs`).
4. ~~**`DllCanUnloadNow` ignored live COM objects**~~ — done and installed 2026-12-28
   (`dll_exports::ModuleRef`).
