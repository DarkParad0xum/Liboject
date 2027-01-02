# Liboject

> **Portable browsers and Thunderbird as well?** That is what [Portaject](https://github.com/DarkParad0xum/Portaject) is for, with
> LibreOffice included. Liboject continues to be maintained for everyone who only wants LibreOffice. Moving needs no new download:
> put `App`, `Profile` and `Liboject.json` into the folder `LibreOffice` of Portaject.

[Deutsch](README.de.md)

Liboject downloads LibreOffice, puts it together the way you want it, starts it as a portable copy and keeps it up to date.
Everything stays in one folder: nothing is installed into Windows, no admin rights are needed, and you can move the folder or
take it with you on a USB drive.

![Overview](docs/screenshots/en/overview.png)

- **Your choice:** 16 components, 123 languages and 57 dictionaries can each be ticked or unticked. If you change nothing,
  nothing is missing.
- **Straight from the source:** The package comes from The Document Foundation and is only used if its SHA-256 checksum matches.
- **Safe updates:** Every new version is started once as a test before it replaces the old one. If that fails, the old one stays.
- **Your profile stays yours:** Liboject never writes into the profile. Settings, dictionaries and templates survive every update.
- **Preview versions if you like:** the latest version, a branch you stay with, or release candidates too.
- **English and German** user interface, light and dark themes. LibreOffice itself in every language it offers.
- **No extras:** no service, no background task, no runtime to install first.

| | |
| --- | --- |
| ![Scope window](docs/screenshots/en/scope.png) | ![Default settings](docs/screenshots/en/defaults.png) |
| Choose what is installed, with the size of each item | Default settings, LibreOffice itself takes precedence |
| ![Integrate into Windows](docs/screenshots/en/integrate.png) | ![Dark theme](docs/screenshots/en/dark.png) |
| Shortcuts, file types and taskbar, only if you want | Dark theme, here with a preview version |

The pictures show sample data.

## Getting started

You need 64-bit Windows 10 or 11 and about 2.7 GB of free space for the complete selection.
Every update needs that much again for a short time, because the new version is built next to the old one.

1. Download `liboject-<version>-windows-x64-portable.zip` from the
   [Releases](https://github.com/DarkParad0xum/Liboject/releases) page and unpack it, for example to `D:\`.
   It contains the folder `Liboject`. Do not use `C:\Program Files`, write access is missing there.
2. Start `Liboject.exe`, click `Install`, choose the scope and confirm. The download is about 380 MB.
3. Start from the window: `LibreOffice` opens the Start Center, Writer, Calc and the others are below. Or use the
   shortcuts that are in the folder `Liboject` after the installation.

The executable is not signed, so Windows may show a warning on the first start. The checksums are listed with every release.

**Updating Liboject itself:** When there is a new version, it is shown at the top of the window after the start. `Update Liboject` downloads the
package from GitHub, checks with a signature of its own that it is genuine, replaces `Liboject.exe` and restarts. LibreOffice, your
profile and your selection are not touched. If something goes wrong, the old version stays. The menu lets you check at any time and turn
off the check at startup.

![Notice of a new Liboject](docs/screenshots/en/new-version.png)

**By hand** still works, and up to version 1.2.1 it is the only way: replace `Liboject.exe` with the one from the new package. Everything else stays.

## Scope

| Preset | On disk | What is missing |
| --- | --- | --- |
| Complete | about 1590 MB | nothing |
| Reduced | about 660 MB | all languages and dictionaries except yours and English, additional icon sets, tools and extras |
| Minimal | about 530 MB | also Python, PDF import, tabbed interface, gallery, macros and Java, Base, templates, extensions, rare file formats, Explorer integration, color palettes |

The sizes are for English. Another language of your own adds its texts and dictionaries, German for example about 90 MB.

You can go on from any preset and change single items. The window explains for each of them what you lose.

**Math** is never left out by a preset. Without it, documents with formulas lose them when saved, including Word files.

Liboject remembers what you left out, not what you kept. Anything a new LibreOffice version adds is therefore included.
If you change the scope later, the button offers `Set up again`. That downloads the package once more, unless it was kept.

Two options belong to no preset and are off by default:

- **Keep installation file:** As long as the version stays the same, a different selection then needs no download. When a new
  version arrives, the old file is replaced.
- **Offline help:** puts the help in your language on disk. Otherwise F1 opens it online. A small download, also possible later.

Under "Default settings" you can turn off the tip of the day, the welcome window, donation notes and others, and choose
colors and zoom. A tick means on, as everywhere else. These are only defaults: whatever you set in LibreOffice itself takes precedence.

## Versions

- **Always the latest:** the newest finished version.
- **Preview versions too:** also release candidates until the finished version is out. Meant for testing. Alphas and betas are
  not offered.
- **Stay with a branch,** for example 26.2: only updates within it.

Going back to an older version is possible. Liboject asks first and copies the profile to `Profile <old version>`, because an
older LibreOffice may not fully understand the profile of a newer one.

## Integrate into Windows

Offered once after the first installation, later in the menu. Everything is optional, applies only to your user account and can
be removed again:

- shortcuts for all installed programs on the desktop and in the start menu
- the same in the folder of Liboject. The first installation already creates them, untick to remove them.
- LibreOffice as a choice for office documents. What a double click opens is still decided by you in the Windows settings.
- pinning to the taskbar, Windows asks for each program

If you move the folder, Liboject offers to update the shortcuts and file types. Those in the folder itself move along.

**Removing Liboject:** first untick everything under "Integrate into Windows", then delete the folder.

**Two copies,** for example finished and preview version: use two folders, each with its own `Liboject.exe` and profile. Shortcuts
and file types exist only once, the copy where you ticked them last gets them.

## What is where

```
Liboject\
├── Liboject.exe
├── LibreOffice.lnk, LibreOffice Writer.lnk and the other shortcuts
├── Liboject.json    your selection, appearance, window position
├── App\             LibreOffice, replaced completely with every update
├── Paket\           only with "Keep installation file"
└── Profile\         your LibreOffice profile, the only folder worth backing up
```

All paths are derived from the program folder at startup, the drive letter does not matter.

## Good to know

- **Outside the folder** Liboject only writes what you tick under "Integrate into Windows", and a crash report to
  `%LOCALAPPDATA%\Liboject` if it ever crashes.
- **LibreOffice's own update check** is turned off by default, because Liboject does that. You can turn it back on.
- **Network:** The proxy and the certificate store of Windows are used. The menu has a setting for your own download source.
- **Close LibreOffice** before updating, otherwise Liboject asks you to.
- **Interrupted installation:** If the replacement is cut off halfway, Liboject restores the previous state at the next start.

## Building it yourself

You need Rust (target `x86_64-pc-windows-msvc`), the Visual Studio Build Tools and PowerShell.

```powershell
.\build.ps1
```

The result is in `release\<version>`. Tests: `cargo test`. Tests with a real package only run on request: set `LIBOJECT_MSI` to
an MSI and use `cargo test --release -- --ignored`. Comments and commit messages are in German.

## License and trademarks

Liboject is released under the [MIT License](LICENSE), as is the copy of Frameject. The licenses of the built-in packages are in
[assets/LIZENZEN.txt](assets/LIZENZEN.txt) and in the program under "About Liboject".

LibreOffice is not included in the package. It is licensed under the Mozilla Public License 2.0. LibreOffice is a trademark of
The Document Foundation. Liboject is not made by them and is not affiliated with them.

Based on an idea from PorLibOfficeUpd by UndertakerBen and Holgi's shrink script from the Deskmodder forum.
