# Claude Projects Menu

**English** · [العربية](README.ar.md)

Open any of your [Claude Code](https://claude.com/claude-code) projects from the
Windows 11 right-click menu. Each project opens in its own Windows Terminal tab, with its
own color and title, already in the right folder.

![Settings window](doc/images/settings-general.png)

## What it does

- **Finds your projects by itself** from Claude Code's history. Folders can also be added by hand.
- **Recent projects first.** Keep favorites at the top, or hide the ones you don't need. The rest are
  under **Other projects**.
- **Tools:** your own commands, such as checking the connection, one click away.
- **Runs a command on open**, such as `claude`: one for all projects, or a different one per project.
- **A color and a title for each project** that stay the same every time.
- **Says why** when a project cannot be opened, and keeps a list of errors.
- **Your projects stay on your computer.** The tool goes online only to look for a newer version:
  once a day it asks GitHub, sending nothing about you or your projects. You can turn this off.

## Requirements

- Windows 11
- Windows Terminal
- Claude Code, already used in at least one project
- Administrator approval during installation, to trust the certificate

## Install

1. Download `ClaudeProjectsMenu-vX.Y.Z-Setup.exe` from the **Releases** page and double-click it.
2. Choose **Install**, then **Yes** when Windows asks for approval.
3. Right-click a folder or the desktop and choose **Claude Projects**.

If Windows says it protected your PC, choose **More info**, then **Run anyway**. It says so because
the program is not signed with a paid certificate.

When a newer version is out, the menu shows **Update available**, which opens the download page.
To update, open the new Setup file; your settings are kept. To remove the tool, open Setup and choose
**Remove**, or use Windows Settings > Apps.

## Settings

Choose **Settings** in the menu. A **?** beside an option explains it.

| Page | What you can change |
|---|---|
| General | What happens when a project opens, how many recent projects are shown, the theme |
| Projects | Name, color and command of one project; keep at the top; hide; add a folder |
| Tools | Your own commands: name, command, color and order |
| Colors | The color list and icon quality |
| About | Version, updates, error list, settings folder |

## How it works

| Part | Role |
|---|---|
| `claude_projects_menu.dll` (`src/`) | The menu itself, loaded by Windows |
| `claude-projects-menu-launcher.exe` (`launcher/`) | Prepares the terminal tab and opens it |
| `claude-projects-menu-settings.exe` (`settings-ui/`) | The Settings window |
| `ClaudeProjectsMenu-Setup.exe` (`setup/`) | The installer, with the package inside it |

It is written in Rust and packaged as MSIX. The launcher is separate because Windows redirects
files written by packaged apps, and Windows Terminal would not see them.
Details: [architecture](doc/architecture.md) and the [full reference](doc/FINAL.md).

## Build from source

Needs Rust (the version is set in `rust-toolchain.toml`), the Windows SDK and PowerShell 7.

```powershell
pwsh -File scripts/test.ps1             # run every test
pwsh -File scripts/install.ps1          # build, sign and install (as administrator)
pwsh -File scripts/install.ps1 -Force   # same, over an installed version
```

The first run creates a signing key in your own Windows certificate store.
GitHub runs the same tests and builds an unsigned package for every change.

## Publish a release

1. Set the version in `Cargo.toml` (the package takes it from there) and describe it in `CHANGELOG.md`.
2. Commit, push to `main`, and wait until the tests pass on GitHub.
3. Run `scripts/publish-release.ps1`. It pushes the tag `vX.Y.Z`.

GitHub then [builds, signs and publishes](.github/workflows/release.yml) that version, without a
further question. The signing key is a secret that only version tags can use.

To check that a downloaded installer was built from this source code:

```powershell
gh attestation verify ClaudeProjectsMenu-vX.Y.Z-Setup.exe --repo aBuZyad/ClaudeProjectsMenu
```

## More

[Changelog](CHANGELOG.md) ·
[Known limitations](doc/FINAL.md#8-known-limitations--future-work)

## License

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), whichever you prefer.

This is an independent tool, not an Anthropic product.
