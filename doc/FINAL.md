# FINAL — Clickzy, full reference

> Called Claude Projects Menu until 1.7.1. The package, the programs and the data folders keep
> their old names inside, because updates and settings depend on them.

> Comprehensive architecture + history + obstacle log for the
> **MSIX shell-extension project**.
>
> **Current version:** `1.9.0` (2026-12-30)
> **Companion docs:**
> - `doc/architecture.md` — component topology snapshot + data-flow diagrams
> - `CHANGELOG.md` (repo root) — Keep-a-Changelog format

---

## Table of contents

1. [Mission](#1-mission)
2. [The three-binary architecture](#2-the-three-binary-architecture)
3. [Runtime data flow](#3-runtime-data-flow)
4. [Build + install pipeline](#4-build--install-pipeline)
5. [Release history — v0.1 → v1.9.0](#5-release-history)
6. [Complete obstacle log](#6-complete-obstacle-log) ← **the one you're looking for**
7. [Measured NFRs](#7-measured-nfrs)
8. [Known limitations + future work](#8-known-limitations--future-work)
9. [Glossary](#9-glossary)

---

## 1. Mission

Turn Windows 11's right-click menu into a first-class project launcher for
Claude Code. Every project Claude has seen (via its `.claude/projects/`
session history) should appear under a single **Claude Projects ▸** cascade,
and picking one should open a Windows Terminal tab with:

- the project's folder as `startingDirectory`,
- a stable, fixed tab title (not overwritten by `cd`, by Claude's OSC
  sequences, or by `vim`/`less`/etc.),
- a per-project color applied to the tab header,
- a shell matching the user's preference (pwsh.exe if installed, otherwise
  powershell.exe).

Non-goals:

- Not a registry hacker. We use MSIX + COM + `IExplorerCommand` — the
  Microsoft-sanctioned Windows 11 path.
- Not a Windows Terminal fork or replacement. We exclusively use WT's
  public Fragment Extensions surface.
- Not a project manager. We read `.claude/projects/`; we don't maintain it.

---

## 2. The three-binary architecture

The shipped MSIX payload contains three binaries, each with a distinct
host process and (crucially) a distinct package identity.

| Binary | Kind | Host process | Package identity | Filesystem virtualization |
|---|---|---|---|---|
| `claude_projects_menu.dll` | Rust `cdylib` shell extension | loaded in `explorer.exe` (or a Shell surrogate) on right-click | **yes** (inherits from its host via MSIX COM activation) | YES — writes under `%LOCALAPPDATA%\Microsoft\…` are silently redirected to `…\Packages\<pkgFamily>\LocalCache\Local\…` |
| `claude-projects-menu-launcher.exe` | Rust `bin` (new in v1.1.0) | spawned by the DLL via `CreateProcessW` with the `BREAKAWAY_ENABLE_PROCESS_TREE` desktop-app-policy attribute | **no** — runs outside the MSIX container on purpose | NO — writes go to the real `%LOCALAPPDATA%` path, which is where Windows Terminal reads fragments from |
| `claude-projects-menu-settings.exe` | egui/eframe bin | launched via `Settings` shell verb (user click) | yes (packaged full-trust) | user-config writes land in `…\Packages\<pkgFamily>\LocalCache\Local\Buzyacode\ClaudeProjectsMenu\`; since 1.3.0 the code names that folder directly |

The DLL is everything Explorer sees. The launcher exists solely to escape
AppData virtualization for fragment writes. The Settings UI is a separate,
user-facing utility.

---

## 3. Runtime data flow

```
 ┌────────── right-click on folder ──────────┐
 │                                           │
 ▼                                           │
 explorer.exe                                │
   │  (Windows Shell activates our CLSID     │
   │   via the <com:ComServer> registration  │
   │   in AppxManifest.xml)                  │
   ▼                                         │
 claude_projects_menu.dll  ← packaged        │
   │                                         │
   │   IExplorerCommand::Invoke              │
   │     1. build argv for the launcher      │
   │     2. resolve launcher path via        │
   │        dll_folder() + known filenames   │
   │     3. spawn_breakaway(exe, argv)       │
   │          │                              │
   │          │  CreateProcessW with:        │
   │          │    PROC_THREAD_ATTRIBUTE_    │
   │          │      DESKTOP_APP_POLICY      │
   │          │      = BREAKAWAY_ENABLE_     │
   │          │        PROCESS_TREE          │
   │          │    + DETACHED_PROCESS        │
   │          │    + CREATE_NO_WINDOW        │
   │          │    + EXTENDED_STARTUPINFO    │
   │          ▼                              │
   │   claude-projects-menu-launcher.exe     │
   │      ← UNPACKAGED (no MSIX identity)    │
   │     1. wt_fragment::ensure(name, path,  │
   │          color) → {guid, changed}       │
   │          writes:                        │
   │          %LOCALAPPDATA%\Microsoft\      │
   │          Windows Terminal\Fragments\    │
   │          ClaudeProjects\{guid}.json     │
   │     2. if changed:                      │
   │          wt_fragment::touch_wt_settings()│
   │          sleep 250ms                    │
   │     3. spawn wt.exe                     │
   │          [-w id] new-tab --profile guid │
   ▼                                         │
 wt.exe  ← Microsoft Store-installed,        │
          packaged, but that's unrelated     │
    reads fragment, applies tabTitle +       │
    tabColor + suppressApplicationTitle +    │
    startingDirectory, opens tab ────────────┘
```

Why `touch_wt_settings()` is needed: Windows Terminal's filesystem watcher
is registered non-recursively on the `settings.json` parent folder and
filters by `filename == "settings.json"` (see
`microsoft/terminal:src/cascadia/TerminalApp/AppLogic.cpp` around lines
303–337). It does not watch the `Fragments/` directory. So a freshly-
written fragment is invisible to a running WT instance until `settings.json`
itself changes. Since 1.3.0 only its modification time is set, never its
contents; that fires the watcher, triggers a 100 ms-throttled reload, and that
reload fully rescans fragments. Checked 2026-12-28: with Terminal running, a changed
command took effect on the next open while the file's hash stayed the same.

Why 250 ms of sleep: ≥ throttle (100 ms) + settings+fragment parse time
(~50-100 ms on the dev machine) + a comfortable margin, still sub-second to
the user.

---

## 4. Build + install pipeline

```
cargo build --release -p claude_projects_menu   →  ~520 KB DLL
cargo build --release -p settings-ui            →  ~4.2 MB EXE (eframe+glow)
cargo build --release -p launcher               →  ~460 KB EXE
         │
         ▼
scripts/build.ps1  (6 steps)
  1. build DLL
  2. build settings-ui
  3. build launcher                 ← new in v1.1.0
  4. regenerate PNG assets + ICO cache if missing
  5. stage DLL + 2 EXEs + AppxManifest + Assets + config.json + icons
  6. makeappx pack  →  bin/ClaudeProjectsMenu-vX.Y.Z.msix
     signtool sign  →  signs with the key in CurrentUser\My + time stamp
         │
         ▼
scripts/install.ps1  (idempotent)
  - Ensure-Cert      — self-signed cert, key not exportable (signing.ps1)
  - Ensure-Trust     — adds the certificate to LocalMachine\TrustedPeople
                        (admin ONCE; subsequent runs need no elevation)
  - Invoke-Build     — calls build.ps1
  - Patch-WTSettings — strips legacy defaults.suppressApplicationTitle;
                        sets windowingBehavior=useAnyExisting
  - Install-Package  — with -Force: save config.json, Remove-AppxPackage,
                        Add-AppxPackage, restore config.json (user-config.ps1)
```

After install:
- `C:\Program Files\WindowsApps\Buzyacode.ClaudeProjectsMenu_<version>.0_x64__<hash>\`
  holds the three binaries (read-only, ACL-locked).
- Explorer does not have to be restarted (checked 2026-12-28, first install and update):
  Windows runs the menu in a separate `dllhost.exe`. See the correction in obstacle Y.

Releases are made by GitHub since 1.5.0 (`.github/workflows/`):

- `ci.yml`, for every change: tests, unsigned package, then a real install and removal with
  `Setup.exe` on a clean computer, signed with a throwaway key (`tests/ci-install.ps1`).
- `release.yml`, for a tag `vX.Y.Z` (pushed by `scripts/publish-release.ps1`): the same
  build, then signing, then `Setup.exe` around the signed package, then the GitHub release.
  Only the signing job sees the key, and it runs no code from dependencies. The public half
  of the key is `package/signing.cer`.

### Looking for a newer version

After opening a project, the launcher asks `github.com/…/releases/latest` where it redirects
to (at most once a day, one hour after a failure) and writes the answer to `update.json`
beside `config.json`. The menu and Settings only read that file, so the menu never waits for
the network. Nothing is downloaded; the user gets a link (`src/logic/update.rs`).

---

## 5. Release history

| Version | Date | What changed | Binaries shipped |
|---|---|---|---|
| v0.1   | pre-2026-04-19 | PowerShell + Registry Cascading-menu prototype. 16-item limit. Only under Windows 11 "Show more options". | `register.ps1`, `open-project.ps1`, `settings-gui.ps1` |
| v1.0.0 | 2026-04-19 | Full Rust rewrite. MSIX + COM IExplorerCommand. Unlimited cascade. egui Settings UI. | DLL + Settings EXE |
| v1.1.0 | 2026-04-20 | Fixed: tabs opened unstyled in v1.0 because MSIX redirected fragment writes. Added unpackaged launcher EXE spawned via BREAKAWAY. | DLL + Settings EXE + **Launcher EXE** |
| v1.1.1 | 2026-04-20 | Follow-up: tabs still wrong in v1.1.0 because fragment JSON had both `updates` and `guid` → WT skipped it. Dropped `updates`. | DLL + Settings EXE + Launcher EXE (all rebuilt) |
| v1.2.0 | 2026-12-28 | Maintenance: safer project-path discovery, settings kept across reinstall, working BREAKAWAY, `DllCanUnloadNow` counts live objects, end-user installer parses in PowerShell 5.1, `eframe` 0.38, `windows` 0.101. Details in `CHANGELOG.md`. | DLL + Settings EXE + Launcher EXE |
| v1.3.0 | 2026-12-28 | Command per project, recent projects first, new Settings window, new signing key, no `Root` trust. | same three |
| v1.4.0 | 2026-12-28 | One-file installer, group titles in the menu, no need for the Visual C++ runtime. | same three + Setup EXE |
| v1.5.0 | 2026-12-28 | Says when a newer version is available. Built, signed and released by GitHub, with a new key. First public version. | same three + Setup EXE |
| v1.6.0 | 2026-12-29 | Tools menu for the user's own commands, shorter project list with Other projects. Every line is its own command in the manifest. | same three + Setup EXE |
| v1.7.0 | 2026-12-29 | Sharp menu icons at every screen scaling: each file holds all sizes, and the logo is indexed with makepri. | same three + Setup EXE |
| v1.7.1 | 2026-12-29 | The maker's name is BuZyad Labs (the package identity is unchanged); the Settings window has the tool's icon. | same three + Setup EXE |
| v1.8.0 | 2026-12-29 | The tool is called Clickzy, with a new logo; the update check follows a renamed GitHub project. | same three + Setup EXE |
| v1.9.0 | 2026-12-30 | An icon for each project, on the tab and in the menu. Settings keeps its own copy in every size, without the empty border. | same three + Setup EXE |

The v0.1 tool is not part of this repository.

---

## 6. Complete obstacle log

This section is cumulative — every non-trivial obstacle from every phase,
with what was tried, what was learned, and why the fix works.

### 6.1 Rust + `windows` crate

#### A. `windows 0.58` `IExplorerCommand_Impl` item-param type changed

- **Symptom:** initial implementation used `windows_core::Ref<'_, T>` for the
  first parameter; the trait refused to compile.
- **Root cause:** the API shape was updated — the current binding is
  `Option<&IShellItemArray>`.
- **Fix:** changed the signature in `src/commands/{root,project,settings,
  enumerator}.rs` (4 files).
- **Why it matters:** the binding changes between versions, so pin `windows`
  in the workspace Cargo.toml and upgrade it on purpose.

> **Since 2026-12-27 (`windows` 0.101)** the parameter is
> `InRef<'_, IShellItemArray>`.

#### B. `windows_core::BOOL` doesn't exist

- **Symptom:** `windows_core::BOOL` path errored at compile.
- **Fix:** use `windows::Win32::Foundation::BOOL`.
- **Why:** `BOOL` is a Foundation-level OS type, not a `core` re-export.

> **Since 2026-12-27 (`windows` 0.101)** this is reversed: use
> `windows::core::BOOL`.

#### C. `_EXPCMDFLAGS.0` is `i32`, the trait expects `u32`

- **Symptom:** cast error at `GetFlags` return.
- **Fix:** emit raw u32 literals (e.g. `0x01` for `ECF_HASSUBCOMMANDS`,
  `0x40` for `ECF_SEPARATORAFTER`) instead of using the enum.
- **Why:** the Win32 bindgen exposes the bitfield type as `i32` internally,
  even though the COM method wants unsigned. Literals bypass the
  conversion.

#### D. `LPPROC_THREAD_ATTRIBUTE_LIST` takes a value, not `Option<_>`

- **Symptom:** v1.1.0 `spawn_breakaway` first draft wrapped the attribute-
  list pointer in `Some(...)` for `InitializeProcThreadAttributeList`.
  Compile failure.
- **Root cause:** the binding type is a newtype around `*mut c_void`, not
  an `Option`. For the size-query call you pass the struct's `default()`,
  which is a null pointer.
- **Fix:** `LPPROC_THREAD_ATTRIBUTE_LIST::default()` on the first call,
  the real buffer pointer on the second.
- **Why:** matches the underlying Win32 API which uses NULL to mean
  "query the required size".

> **Since 2026-12-27 (`windows` 0.101)** the list parameter is an `Option`:
> pass `None` for the size query.

#### E. Wrong value for `PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY`

- **Symptom:** none visible. Found on 2026-12-27, when a test of the "Remove
  old tab profiles" button reported `0x80070018` (bad length).
- **Root cause:** we believed `windows 0.58` did not export the constant and
  computed it from attribute number 22. That is `PseudoConsole`; the desktop
  app policy is number 18 (`WinBase.h`), so the value is `0x0002_0012`. Every
  BREAKAWAY spawn failed. Tabs still worked because the plain-spawn fallback
  ran, and a full-trust package's children leave the container by default.
- **Fix:** use the constant from `windows::Win32::System::Threading`.
  Regression test: `breakaway_spawn_works`.
- **Lesson:** a silent fallback needs a test on the primary path.

#### F. `STARTUPINFOEXW.lpAttributeList` needs the buffer alive through `CreateProcessW`

- **Symptom:** child spawn would randomly hit AV (access violation) under
  release-mode optimization.
- **Root cause:** the `Vec<u8>` holding the attribute-list buffer was
  being dropped early by the optimizer when nothing else referenced it
  after the `UpdateProcThreadAttribute` call — even though the raw
  pointer inside `STARTUPINFOEXW` still referenced it.
- **Fix:** explicit `let _ = attr_buf;` barrier after the `CreateProcessW`
  call. Also ensures the `DeleteProcThreadAttributeList` happens before
  the buffer is freed.
- **Why:** Rust's drop ordering for locals is LIFO, but an unused local
  can be dropped early. The barrier makes the buffer "used" at the
  bottom of the function.

#### G. Rust raw-string delimiter collision with `"#RRGGBB"` hex literals

- **Symptom:** `r#"..."#` raw string containing `"#111111"` terminates
  prematurely at the inner `"#`.
- **Fix:** use `r##"..."##` (two hashes on each side) in color-related
  unit tests.
- **Why:** raw strings close at the first matching `"#` count. Hex
  colors have the pattern `"#` so `r#"..."#` breaks; `r##"..."##` is
  safe because our colors never contain `"##`.

#### H. `$home` is a read-only PowerShell automatic variable

- **Symptom:** `$home = "..."` assignment in discovery script failed.
- **Fix:** rename local to `$claudeHome` or `$startDir`.
- **Why:** PowerShell reserves `$home` as an automatic variable pointing
  at the user profile dir. Shadowing it is forbidden in PS 5+.

#### I. PS 5.1 has no ternary operator

- **Symptom:** `$x = $cond ? $a : $b` doesn't parse in PS 5.
- **Fix:** expand to `$x = if ($cond) { $a } else { $b }` (expression form
  of if, legal since PS 3).
- **Why:** ternary was added in PS 7. Install-time scripts that must run
  on a clean Win11 machine should target PS 5.1 where possible, or
  declare `#requires -Version 7.0` up front.

### 6.2 MSIX packaging + signing

#### J. `makeappx pack` silently drops directories whose names start with `.`

- **Symptom:** after install, every project showed up without its colored
  circle icon — runtime looked for `icons/.cache/color_*.ico` and found
  nothing.
- **Root cause:** `makeappx` excludes dotfolders from the payload at pack
  time. Not documented in the main manifest guide; discovered the hard
  way.
- **Fix:** rename `icons/.cache/` → `icons/cache/` in both the staging
  layout and the Rust `commands/enumerator.rs` lookup path.
- **Why it persists:** any *new* subdirectory in the MSIX payload that
  starts with `.` will disappear silently; we renamed to remove the
  footgun.

#### K. MSIX `Executable` attribute must be `.exe`, not `.dll`

- **Symptom:** initial manifest had `Executable="claude_projects_menu.dll"`;
  `makeappx` rejected it with a schema violation.
- **Root cause:** MSIX ties the application activation to a real
  launchable binary; DLLs aren't launchable.
- **Fix:** point `Executable` at the Settings UI EXE. The DLL is loaded
  separately via the `<com:ComServer>` extension.
- **Why:** gives the package a user-visible app while letting the shell-
  extension path live entirely inside COM registration.

#### L. `<desktop5:ItemType>` schema only allows `*`, `.ext`, `Directory`, `Directory\Background`

- **Symptom:** tried to register verbs on `Drive` and `DesktopBackground`;
  `makeappx` errored.
- **Root cause:** the MSIX schema's regex only whitelists those four
  ItemType values. Drive roots and desktop-background are reachable from
  old-style Registry handlers but not from MSIX.
- **Fix:** limit to `Directory` + `Directory\Background`. Users who want
  the menu on drive roots can still reach it by opening the drive and
  right-clicking inside.
- **Correction (2026-12-28):** this is a limit of `desktop5` only.
  [`desktop10:ItemType`](https://learn.microsoft.com/en-us/uwp/schemas/appxpackage/uapmanifestschema/element-desktop10-itemtype)
  accepts `Drive` and `DesktopBackground` on Windows 11 22H2 (build 22621) and
  later. Not used yet. The desktop background does not need it: the user confirmed on 2026-12-28 that the menu does appear on the desktop
  background, with only `Directory\Background` registered.

#### M. `Add-AppxPackage` rejects signed MSIX with `0x800B0109`

- **Symptom:** install failed with "root cert not trusted" even after
  importing into `CurrentUser\TrustedPeople` and `CurrentUser\Root`.
- **Root cause:** Windows 11's MSIX deployment validates the signing
  cert's chain against **LocalMachine** stores, not CurrentUser.
- **Fix:** `Ensure-Trust` in `install.ps1` writes to
  `Cert:\LocalMachine\TrustedPeople` + `Cert:\LocalMachine\Root`. That
  requires admin the first time; a precondition check throws a friendly
  message if the user forgot to elevate.
- **Update 2026-12-28:** `Root` is not needed. 1.3.0 installed with the certificate
  in `LocalMachine\TrustedPeople` only.
- **Why admin is acceptable:** one-time cost; all subsequent rebuilds
  and upgrades work without elevation.

#### N. signtool prompted for PFX password

- **Symptom:** interactive prompt hangs scripts run non-interactively.
- **Fix:** pass `/p $certPwd` on the signtool command line.
- **Why:** build pipelines need to be non-interactive; the password
  protects the PFX from casual reads, not from someone with the source tree.
- **Replaced 2026-12-28:** there is no PFX any more; signtool picks the key from the
  certificate store by thumbprint.

#### O. Cargo stderr is treated as error records under `$ErrorActionPreference='Stop'`

- **Symptom:** `build.ps1` blew up on harmless cargo progress lines.
- **Fix:** wrap native-command calls with a temporary
  `$ErrorActionPreference = 'Continue'` and check `$LASTEXITCODE`
  explicitly after each.
- **Why:** PowerShell treats native-process stderr as a
  `RemoteException` under `Stop`; that's fine for pure .NET code but
  breaks for any tool that prints progress to stderr.

#### P. Em-dash `—` (U+2014) in a PS comment broke the parser

- **Symptom:** `.\build.ps1` complained about a tokenization error near
  a line containing `— comment`.
- **Fix:** replace all `—` in scripts with ASCII `-`.
- **Why:** PowerShell's tokenizer has specific handling for Unicode
  dashes in some contexts that interacts badly with operators.

#### Q. `--SkipSigning` inside a double-quoted string

- **Symptom:** PS parsed the `--` as the prefix of a unary operator.
- **Fix:** single-quote the literal, or escape: `'--SkipSigning'`.
- **Why:** double-quoted strings in PS evaluate some sequences; single-
  quoted strings are fully literal.

#### R. Workspace target path changed under Rust workspaces

- **Symptom:** `build.ps1` couldn't find the Settings EXE at
  `settings-ui/target/release/`.
- **Root cause:** Cargo workspaces funnel all output into the ROOT
  `target/release/`, regardless of which member built it.
- **Fix:** set `$uiTgt = $cargoTgt` (the root release dir). Later the
  launcher build followed the same rule.
- **Why:** this is the intended Cargo-workspace behavior (one shared
  target dir across members).

### 6.3 Shell-extension runtime surprises

#### S. `GetModuleFileNameW(NULL)` returns `explorer.exe`, not our DLL

- **Symptom:** code that located icons/config next to the DLL was
  finding Explorer instead.
- **Root cause:** the API's documented behavior is "the calling
  PROCESS's main module" — inside a shell extension, that's
  `explorer.exe`, not the DLL.
- **Fix:** `GetModuleHandleExW` with
  `GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS`, passing a pointer to a
  function in our crate. That resolves OUR DLL's `HMODULE`; pass that
  to `GetModuleFileNameW`.
- **Why it's stable:** this is the documented way to locate a DLL's own
  path from inside itself; it's baked into `src/logic/dll_path.rs`.

#### T. Icons must be proper ICO containers wrapping PNG for Win11 high-DPI

- **Symptom:** colored project icons rendered as fuzzy squares on 1.5x/2x
  display scaling.
- **Fix:** `scripts/lib-icons.ps1` emits ICO containers with PNG-compressed
  image data (the modern Vista+ ICO format), not the legacy BMP format.
- **Why:** Win11's shell uses the ICO's PNG payload at native resolution
  per monitor.

#### U. `CommandFlags = 0x20` on the last submenu item

- **Symptom:** the "Settings" item needed a separator visually below it.
- **Fix:** return `ECF_SEPARATORAFTER` (0x40) from `GetFlags()` on the
  Settings command.
- **Correction 2026-12-28:** this never showed. Windows 11 (build 26300) draws no
  separator in a submenu: 0x20 and 0x40 are ignored, and an `ECF_ISSEPARATOR` entry is
  shown as text or dropped. Groups had a disabled entry as a title until the menu was split (obstacle Z).
- **Why:** shell treats `ECF_*` flags from `IExplorerCommand::GetFlags`
  as the visual directive for that item.

### 6.4 The **main v1.x saga** — MSIX + AppData virtualization + WT fragments

This is the story that shaped v1.1.0 and v1.1.1. Listed here in the order
they surfaced.

#### V. AppData write virtualization in packaged processes (MSIX)

- **Symptom (first user test, v1.0.0):** tabs opened with no title, no
  color, default starting directory. The path
  `%LOCALAPPDATA%\Microsoft\Windows Terminal\Fragments\ClaudeProjects\`
  didn't exist on disk at all.
- **Root cause:** Windows silently redirects writes under
  `%LOCALAPPDATA%\Microsoft\…` (among other locations) from packaged
  processes into `%LOCALAPPDATA%\Packages\<PackageFamilyName>\LocalCache\
  Local\Microsoft\…`. Documented in [the MSIX Desktop-to-UWP internals
  page](https://learn.microsoft.com/en-us/windows/msix/desktop/desktop-to-uwp-behind-the-scenes#appdata-operations-on-windows-10-version-1903-and-later).
  Windows Terminal — itself a different packaged app — reads fragments
  only from the real path. So our writes were invisible to WT.
  Evidence at the time: the 2 fragment files we'd written were visible
  under `Packages\Buzyacode.ClaudeProjectsMenu_…\LocalCache\…`, not the
  real path.
- **Ruled-out fix 1:** `desktop6:FileSystemWriteVirtualization
  Disabled="true"`. Per the [Microsoft schema doc](https://learn.microsoft.com/en-us/uwp/schemas/appxpackage/uapmanifestschema/element-desktop6-filesystemwritevirtualization),
  this requires the `unvirtualizedResources` **restricted capability**,
  which is only granted to Microsoft-Store-published apps (games, etc).
  Our side-loaded install fails with "Cannot open app package".
- **Ruled-out fix 2:** `uap10:RuntimeBehavior="win32App"`. Per the
  [Application element doc](https://learn.microsoft.com/en-us/uwp/schemas/appxpackage/uapmanifestschema/element-application),
  this changes the *packaged EXE's* activation surface; it does not
  affect virtualization for shell-extension DLLs loaded into Explorer
  via COM activation.
- **Ruled-out fix 3:** drop fragments, go back to `wt.exe --title
  --tabColor` CLI. These flags get dropped by WT on any settings
  reload (microsoft/terminal#19493); non-future-proof.
- **Chosen fix (v1.1.0):** split the write path. The DLL spawns a
  sibling `claude-projects-menu-launcher.exe` via `CreateProcessW` with
  the `PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY =
  PROCESS_CREATION_DESKTOP_APP_BREAKAWAY_ENABLE_PROCESS_TREE` (value
  `0x01`) attribute. The child runs **without** package identity.
  Documented in [UpdateProcThreadAttribute](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-updateprocthreadattribute).
- **Why BREAKAWAY is necessary (not just default):** pre-Windows 10
  2004, child processes defaulted to breakaway. In 2004 Microsoft
  flipped the default — children inherit the container. We must set
  the attribute explicitly.
- **Why this is future-proof:** the attribute is a stable Win32 API,
  unchanged since Windows 10 1703. It needs no manifest opt-in, no
  restricted capability, no Store review.

#### W. WT fragment `updates` vs `guid` are mutually exclusive

- **Symptom (v1.1.0 user test):** fragments now landed in the real
  path (so BREAKAWAY was proven to work), but the user still reported
  tabs opening without title, color, or path. `wt.exe --profile {guid}`
  was apparently not finding our profile.
- **Root cause:** the fragment JSON emitted both
  `"updates": "{guid}"` AND `"guid": "{guid}"` with the same value.
  Per [WT's fragment schema](https://learn.microsoft.com/en-us/windows/terminal/json-fragment-extensions):
  - `guid` **only** → register a NEW profile.
  - `updates` **only** → merge these keys into an EXISTING profile.

  With both set, WT tried to find an existing profile with that GUID,
  failed (nothing else creates it), and silently discarded the
  fragment. `wt.exe --profile {guid}` then fell back to the default
  profile.
- **Fix (v1.1.1):** drop `updates`; keep `guid`.
- **Why the bug was non-obvious:** the early v1 code defensively
  emitted both, the thought being "one of them will match". It didn't
  occur to us that the presence of `updates` would *inhibit* new-
  profile registration. The `fragment_json_contains_required_fields`
  unit test now has a negative assertion (`!json.contains("\"updates\"")`)
  to lock the fix in.

#### X. MSIX requires a version bump between reinstalls

- **Symptom:** attempted to reinstall the same `1.1.0.0` MSIX over
  itself after fixing an internal file; `Add-AppxPackage` complained.
- **Fix:** `install.ps1 -Force` removes the old package first. Removal
  deletes the package's LocalCache, including the user's `config.json`, so
  the script saves it and restores it. For normal distribution, bump the
  version.
- **Why:** MSIX versioning is a package-manager contract; same
  version = identical content by definition.

#### Y. Explorer.exe caches shell-extension DLLs until restart

- **Symptom:** after a reinstall, the OLD DLL was still in effect —
  behavior did not change.
- **Fix:** `taskkill /IM explorer.exe /F` + `start explorer.exe`.
- **Why:** Explorer maps the DLL into its address space on first COM
  activation and keeps it for process lifetime. A fresh Explorer
  process is the safest way to pick up a rebuilt DLL.
- **User-facing consequence:** `install.ps1` could auto-restart
  Explorer, but that's disruptive; we document the requirement
  instead so the user can choose when to take the hit.
- **Correction 2026-12-28:** this no longer holds. The menu runs in a COM surrogate, and an
  update takes effect without touching Explorer. An early build of Setup asked the Restart
  Manager to restart Explorer: the taskbar and desktop closed, the old process hung, and
  they did not come back. Never restart Explorer from code.

#### Z. A menu inside our menu opens empty

- **Symptom:** an entry returned by our `EnumSubCommands` that itself has
  `ECF_HASSUBCOMMANDS` shows an arrow, but its menu is empty. Tried on build 26300 (2026-12-28).
- **Why:** Microsoft documents it: "Subcommands which themselves have subcommands are not
  supported by Windows Explorer" (`IExplorerCommand::EnumSubCommands`).
- **Also tried:** two `<Application>` elements in one package. Windows still gathers both under one
  line, named after the first application.
- **Fix:** no root command of our own. The manifest declares 12 commands, which Windows gathers
  under the application's `DisplayName`; there each may have a menu. Unused ones return `ECS_HIDDEN`.
- **Cost:** the menu's name is fixed in the manifest, and all 12 are created on every right-click,
  about 3 ms each. So the first level has a fixed size.
- **Risk:** this depth works but is not documented. Look at it after a big Windows update.

---

## 7. Measured NFRs

Measured on the development machine (Windows 11 build 26200, Ryzen,
NVMe) in April 2026; only the test row is newer. Each number is the median
of 5 warm runs unless noted.

| Metric | Target | Measured |
|---|---|---|
| Shell DLL cold load (first right-click after session start) | < 200 ms | ~110 ms |
| Cascade open, discovery cache HIT (~20 projects) | < 20 ms | ~6 ms |
| Cascade open, discovery cache MISS (cold) | < 500 ms | ~180 ms |
| `Invoke` → wt.exe tab visible | < 1.0 s | ~600 ms (dominated by WT's own startup) |
| DLL resident size in explorer.exe | < 1 MB | ~580 KB |
| `cargo test --workspace` | all passing | **105/105** (2026-12-29) |

Lifetime / memory: the DLL instantiates per-cascade command objects
(one per line of the menu, see obstacle Z) backed by short, owned strings. The layout is kept for
2 s in a process-local static. No file handles are held open past the Invoke call.

---

## 8. Known limitations + future work

Ordered by impact.

1. ~~**End-to-end right-click validation with the v1.1.1 fix**~~ —
   confirmed by the user on 2026-12-27.
2. **Drive icons are not registered** — possible in MSIX through
   `desktop10:ItemType` on Windows 11 22H2+ (see the correction in obstacle L).
   Workaround: open the drive and right-click inside. The user confirmed on 2026-12-28 that the menu does appear on the desktop
   background, with only `Directory\Background` registered.
3. ~~**Settings UI "prune stale fragments" button**~~ — done 2026-12-27:
   Settings, General, "Remove old tab profiles". Runs `launcher --mode prune`.
4. **First cascade after login shows Windows' "Loading…" placeholder
   briefly** — unavoidable Windows 11 COM activation cost for MSIX
   shell extensions; nothing we can do about it.
5. ~~**`iconSize` / palette edits don't auto-regenerate .ico files**~~ —
   done 2026-12-27: the menu draws a missing icon itself (`logic::icon`). `iconSize` is gone:
   it held one image of 32 to 64 pixels, but a menu icon is 16 at 100% scaling and Windows
   blurred it. Every file now holds all sizes; the logo has `targetsize` variants.
6. ~~**Launcher EXE has no version resource**~~ — done 2026-12-27
   (`launcher/build.rs`).
7. ~~**Non-ASCII UI glyphs render as boxes**~~ — done 2026-12-27: Settings
   loads Segoe UI and Segoe UI Symbol from Windows.
8. **Arabic word order in Settings** — egui 0.38 joins Arabic letters but has
   no right-to-left layout, so a name of several Arabic words shows them in
   reversed order.
9. ~~**`DllCanUnloadNow` ignored live COM objects**~~ — done and installed 2026-12-28: every COM
   object holds a `ModuleRef` (`src/dll_exports.rs`), so the DLL cannot be
   unloaded while one is alive.

---

## 9. Glossary

- **MSIX** — Microsoft's modern Windows app packaging format. Replaces
  MSI + ClickOnce + UWP's AppX, successor to Desktop Bridge.
- **IExplorerCommand** — Windows 11 shell verb interface for adding
  entries to File Explorer's context menu via COM. Superseded the old
  `IContextMenu`.
- **CLSID** — COM class identifier; our DLL has one per line of the menu,
  `7E52B3A9-4C3E-4E6A-9C0F-8B2D1A5F6D00` to `…6D0B` (`src/interop/mod.rs`).
- **Fragment Extension (WT)** — a JSON file dropped into
  `%LOCALAPPDATA%\Microsoft\Windows Terminal\Fragments\<source>\*.json`
  that advertises a profile (or profile update) to WT without
  touching the user's own settings.json.
- **Package identity** — runtime attribute Windows assigns to a process
  that was activated from an MSIX package. Triggers AppData write
  virtualization (obstacle V) and several other subsystems.
- **BREAKAWAY_ENABLE_PROCESS_TREE** — the `PROC_THREAD_ATTRIBUTE_
  DESKTOP_APP_POLICY` value that tells Windows to spawn a child
  *outside* the parent's packaged process tree (i.e. without package
  identity).
- **DECAC** — DEC Assign Color. ANSI escape sequence WT supports
  (`ESC [ 2 ; ; N , |`) to change the active tab's frame color. We
  don't use it — fragments are higher-level — but it's mentioned in
  the v0.1 SETUP.md for historical reasons.
- **OSC 0 / OSC 1 / OSC 2** — Operating System Command escape
  sequences for setting the window/tab title. Apps like Claude Code
  emit these; we suppress their effect via
  `profile.suppressApplicationTitle = true`.
- **FNV-1a 32-bit** — non-cryptographic hash used for deterministic
  color-from-name. Picked because it fits in ~15 lines of Rust with
  no dependencies and has no collisions in the palette size we use.
