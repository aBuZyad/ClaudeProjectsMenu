<div align="center">

<img src="package/Assets/Square44x44Logo.targetsize-256.png" width="96" alt="Clickzy logo">

# Clickzy

**Your Claude Code projects, one right-click away.**

Right-click in Windows 11, pick a project, and it opens in its own terminal tab:<br>
in the right folder, with its own color and name.

[![Latest version](https://img.shields.io/github/v/release/aBuZyad/Clickzy?label=version&color=4338E0)](https://github.com/aBuZyad/Clickzy/releases/latest)
[![Tests](https://github.com/aBuZyad/Clickzy/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/aBuZyad/Clickzy/actions/workflows/ci.yml)
![Windows 11](https://img.shields.io/badge/Windows-11-4338E0)
[![License: MIT or Apache 2.0](https://img.shields.io/badge/license-MIT%20or%20Apache%202.0-4338E0)](#license)

### [Download for Windows 11](https://github.com/aBuZyad/Clickzy/releases/latest)

Free and open source · **English** · [العربية](README.ar.md)

<img src="doc/images/demo-en.webp" width="830" alt="Right-click, choose Clickzy, choose a project, and it opens in a colored terminal tab">

</div>

## Why

Opening a project usually means opening a terminal, finding the folder and typing `claude`, many times a
day. Clickzy turns that into one choice in a menu you already use.

## What you get

- **Your projects, already listed.** Clickzy finds them from Claude Code's history. You can add any other folder.
- **The recent ones first.** Keep favorites at the top and hide what you don't need. The rest are under
  **Other projects**.
- **A color and a name for each tab**, the same every time, so you always know where you are.
- **Claude starts by itself**, or any command you choose: one for all projects, or a different one per project.
- **Your own commands under Tools**, such as checking the connection, one click away.
- **Clear messages.** If a project cannot be opened, you are told why.

<div align="center">
<img src="doc/images/menu.webp" width="620" alt="Drawing of the Clickzy menu: Settings, Tools, five projects with colored dots, and Other projects">
</div>

## Install

You need **Windows 11**, **Windows Terminal**, and **Claude Code** used in at least one project.

1. Download `Clickzy-vX.Y.Z-Setup.exe` from the [latest version](https://github.com/aBuZyad/Clickzy/releases/latest) and open it.
2. Choose **Install**, then **Yes** when Windows asks for approval.
3. Right-click a folder or the desktop and choose **Clickzy**.

> [!NOTE]
> Windows may say it protected your PC. Choose **More info**, then **Run anyway**. It says so because the
> program is not signed with a paid certificate. You can [check the file yourself](#check-a-download).

**Update:** the menu shows **Update available**. Open the new Setup file; your settings are kept.<br>
**Remove:** open Setup and choose **Remove**, or use Windows Settings > Apps.

## Make it yours

Choose **Settings** in the menu. A **?** beside an option explains it.

<div align="center">
<img src="doc/images/settings-tools.png" width="700" alt="The Tools page in Settings, with three commands">
<br><br>
</div>

| Page | What you can change |
|---|---|
| General | What happens when a project opens, how many recent projects are shown, the theme |
| Projects | Name, color, icon and command of one project; keep at the top; hide; add a folder |
| Tools | Your own commands: name, command, color and order |
| Colors | The color list |
| About | Version, updates, error list, settings folder |

## Questions

<details>
<summary><b>Does it send my projects anywhere?</b></summary>

No. Your projects stay on your computer. Clickzy goes online only to ask GitHub, once a day, whether there is
a newer version. It sends nothing about you or your projects, and you can turn it off.
</details>

<details>
<summary><b>Why does it ask for administrator approval?</b></summary>

Windows installs this kind of package only if it trusts the certificate that signed it. Setup adds that
certificate to **Trusted People** on your computer, and this needs approval.
</details>

<details>
<summary><b>A project is missing from the menu. What can I do?</b></summary>

Look under **Other projects**. If it is not there, open **Settings > Projects** and add its folder. Clickzy
lists a project by itself after you have used Claude Code in it.
</details>

<details>
<summary><b>Is it made by Anthropic?</b></summary>

No. Clickzy is an independent tool by BuZyad Labs that works with Claude Code.
</details>

---

## For developers

Clickzy is written in Rust, uses Microsoft's [`windows`](https://crates.io/crates/windows) crate for the
Windows APIs, and is packaged as MSIX.

### How it works

```mermaid
flowchart LR
    U([Right-click]) --> M["Menu<br/>claude_projects_menu.dll"]
    H[("Claude Code history")] --> M
    M -->|project chosen| L["Launcher<br/>claude-projects-menu-launcher.exe"]
    M -->|Settings| S["Settings<br/>claude-projects-menu-settings.exe"]
    S --> C[("config.json")]
    C --> M
    L -->|name, color, folder, command| F[("Terminal profile")]
    L --> T["Windows Terminal tab"]
    F --> T
    L -.->|once a day| G["GitHub: newest version?"]
```

| Part | Role |
|---|---|
| `claude_projects_menu.dll` (`src/`) | The menu itself (`IExplorerCommand`), run by Windows in a COM surrogate process |
| `claude-projects-menu-launcher.exe` (`launcher/`) | Writes the terminal profile, opens the tab, and looks for updates |
| `claude-projects-menu-settings.exe` (`settings-ui/`) | The Settings window (egui) |
| `Clickzy-Setup.exe` (`setup/`) | The installer, with the package inside it |

Two decisions explain most of the design:

- **The launcher is a separate program outside the package.** Windows redirects files that packaged apps write
  under `AppData`, so Windows Terminal would never see the profiles.
- **Only the launcher goes online.** The menu reads the last answer from a file and never waits for the network.

More: [architecture](doc/architecture.md), [full reference](doc/FINAL.md) with every obstacle met on the way,
and [known limitations](doc/FINAL.md#8-known-limitations--future-work).

### Build from source

Needs Rust (the version is set in `rust-toolchain.toml`), the Windows SDK and PowerShell 7.

```powershell
pwsh -File scripts/test.ps1             # run every test
pwsh -File scripts/install.ps1          # build, sign and install (as administrator)
pwsh -File scripts/install.ps1 -Force   # same, over an installed version
```

The first run creates a signing key in your own Windows certificate store. GitHub runs the same tests for
every change, and also builds, installs and removes the package.

### Check a download

Every release is built and signed on GitHub from this source code, not on somebody's computer. To check a
downloaded installer:

```powershell
gh attestation verify Clickzy-vX.Y.Z-Setup.exe --owner aBuZyad
```

<details>
<summary><b>Publish a release</b></summary>

1. Set the version in `Cargo.toml` (the package takes it from there) and describe it in `CHANGELOG.md`.
2. Commit, push to `main`, and wait until the tests pass on GitHub.
3. Run `scripts/publish-release.ps1`. It pushes the tag `vX.Y.Z`.

GitHub then [builds, signs and publishes](.github/workflows/release.yml) that version, without a
further question. The signing key is a secret that only version tags can use.
</details>

Found a problem or have an idea? [Open an issue](https://github.com/aBuZyad/Clickzy/issues).
What changed in each version: [changelog](CHANGELOG.md).

## License

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), whichever you prefer.

This is an independent tool, not an Anthropic product.
