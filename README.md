<div align="center">
  <img src="assets/logo.svg" alt="Hexway" width="120" />

  # Hexway

  **A taskbar and Start menu for Windows 11, made to stand in for Windows' own.**

  ![Platform: Windows 11, x64](https://img.shields.io/badge/platform-Windows_11_x64-informational)
  ![Rust 1.85 or newer](https://img.shields.io/badge/rust-1.85%2B-orange)
  ![Licence: AGPL-3.0](https://img.shields.io/badge/licence-AGPL--3.0-blue)
  ![Version 1.4.3](https://img.shields.io/badge/version-1.4.3-informational)

  [hexway.douay.me](https://hexway.douay.me) - [Download](https://github.com/Altervayne/hexway/releases/latest)
</div>

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/media/start-glass-light.webp">
  <img src="docs/media/start-glass.webp" alt="A Windows desktop with Hexway as a dock at the bottom and a top bar with processor and memory readouts, tray icons and the clock. Hexway's Start is open, with tiles in groups and a panel of folders and tools beside them." width="100%">
</picture>

---

Hexway puts its own bar on any edge of any screen, with its own Start behind the button. It is written in Rust
and draws itself with Direct2D: there is no browser engine inside.

When you first run it, it sits beside the Windows taskbar and leaves it as it is. Replacing that taskbar is a
switch you turn on later, with a 15 second trial that undoes itself if you do not answer.

## What you use

### The bar

- **Your windows**, grouped by app or one button each, with live previews, jump lists, pins, badges and
  progress. Icons only, or with titles.
- **One bar per screen**, each with its own edge, size and content. A bar can hide at its edge, and a side bar
  can be a slim strip or a wide column with names.
- **Hives**: named groups of windows. One click brings a group forward, each window back in its place, and
  minimizes the rest. A second click puts everything back.
- **At the end of the bar**: processor and memory readouts (and network speeds on a horizontal Console bar), the clock and up to two world clocks, media
  controls, and marks for a microphone, camera or location in use. The clock opens a calendar that can read your
  local `.ics` files.

### Start

- **Tiles in four sizes** on pages you arrange freely, with folders, labels and tabs. A side panel holds your
  folders, tools and power.
- **Search** for apps, open windows, commands and settings.
- **Answers as you type**, worked out on your PC: `12.5% of 80`, `10 km in mi`, `255 in hex`, `#F28C28`, `time
  in Montreal`, `days until 25 December`.

### The looks

- **Premium** has soft gradients and rounded plates. **Console** has cut corners, frames and dot texture.
  **Glass** blurs what is behind it, in three materials: Frosted, Smoked corridor, and Lens in a colour you
  pick.
- **Three forms**: a docked strip, islands, or a **dock** with a top bar. The dock's icons grow under the
  pointer, and it can move aside for windows. The top bar holds the tray and the clock, and can show the menus
  of the app in front.
- **The files shelf** hangs from the middle of the main screen's top bar. Drop files on it to keep links to
  them, and drag them out again where you need them. A file from a temporary folder, such as a picture dragged
  from a web page, gets a copy of its own, so it is still there later.
- Six presets, dark and light, and your own colours. A colour that would make text unreadable is refused or
  adjusted, and Settings tells you.

| Premium | Console |
|---|---|
| ![Hexway's Start in the Premium look, with rounded tiles on a warm dark ground, above a bar docked at the bottom.](docs/media/start-premium.webp) | ![The same Start in the Console look, with cut corners, thin frames and capital letters on dark blue.](docs/media/start-console.webp) |

### The quick ring

Up to eight items around the pointer, and an item can open a ring of its own. Hold the shortcut, point and let
go, or tap it and click. It opens from a shortcut, a mouse side button, or a click with Ctrl, Alt or Shift held, each off until you choose it.

### Routines

A routine opens a set of apps, files and links in order, waits for each window, and puts it where you chose, on
the screen you chose. The bar shows the step under way and a Stop button. A routine lists every step and asks
before its first run, and asks again if what it runs has changed.

## Modules

Four tools are made for Hexway, and none of them is built in: Setup asks which ones you want, and running it
again adds or removes them.

- **Hexsnap** takes screenshots, records an area of the screen to MP4, and reads text from the screen. Its
  editor marks up pictures, and cuts, crops and captions recordings.
- **Hexpick** copies the colour of any pixel and keeps the ones you picked.
- **Hexspan** measures distances and boxes on the screen.
- **Hexboard** keeps a clipboard history you can search, preview and paste from. It records nothing until you
  say yes.

Hexsnap, Hexpick and Hexspan also run without Hexway. Hexboard needs it running.

## What it does to your PC

**Replacing the taskbar.** With the switch on, Hexway hides Windows' taskbar on every screen while it runs, and
takes over the tray icons, badges and progress. It does not patch Explorer or load code into it, and Explorer
keeps running. It does rely on parts of Explorer that Microsoft does not document. Hexway checks them as it
takes over and while it runs, and gives the taskbar back if one no longer works. After a Windows feature update,
it runs the 15 second trial again.

**Getting it back.** The Windows taskbar returns when you turn the switch off, quit Hexway from the About page
of its Settings or uninstall it. A small second process watches Hexway: if Hexway crashes or is ended from Task
Manager, it brings the taskbar back within seconds. After a power cut, the next start of Hexway does. By hand,
turn off "Automatically hide the taskbar" in Windows Settings.

**The network.** Hexway goes online for one thing, its updates. Setup has a **Look for updates** line, ticked;
leave it ticked and Hexway asks GitHub about once a day whether there is a newer version. GitHub sees your IP
address, and nothing else about you. The new Setup is downloaded and run only when you choose **Update**, and
Hexway checks its signature first. Turn the check off in Settings > About. There is no account, no telemetry and
no web search. Hexway also asks Windows whether you are online, to draw its icon. Links open in your browser.

**Keyboard and mouse.** Hexway listens to keys or mouse buttons outside its own windows only for features that
need it: the Windows key once you hand it over, an open quick ring, the ring's mouse buttons, and click rings in a
recording.

**Your files.** Settings are plain text in `%APPDATA%\Hexway`. What belongs to this PC, such as backups, the
approvals you gave routines, the shelf's links and copies, and a downloaded update, is in
`%LOCALAPPDATA%\Hexway`. Each module has folders of
its own name beside them. Hexboard's history stays on the PC, encrypted for your Windows account, and leaves out
copies that password managers mark as private. Uninstalling keeps your settings unless you tick the box, which
sends them to the Recycle Bin.

**Known limits**

- **Screen readers cannot read Hexway yet.** If you rely on Narrator or another one, keep the Windows taskbar.
- Widgets, Task view and Windows' search box are not on the bar; their shortcuts still work. Notifications stay
  Windows' own, and the bell opens its notification center.
- Start's search does not look for files.
- Hexway never runs as administrator, so Windows can refuse it some actions on windows that do.
- Many apps, browsers among them, have no menus the top bar can show.

## Requirements

- Windows 11, 64-bit (x64). No administrator rights.
- For Glass, capable graphics and Windows' transparency effects on. It shows as solid colours otherwise.
- For recordings on a Windows N edition, Microsoft's Media Feature Pack.

## Install

Download `Hexway-Setup-<version>.exe` from the
[latest release](https://github.com/Altervayne/hexway/releases/latest) and run it. It installs for your account
only, asks which modules you want, and leaves Start with Windows off unless you tick it.

**Windows will warn you.** Hexway is not signed with a certificate, so Windows warns on the first download. An
update downloaded by Hexway shows no such warning; Hexway checks its signature instead. If Smart App Control is
on, Windows may refuse Setup and Hexway, and there is no exception for one app.

To check the file you downloaded, compare its SHA-256 with `SHA256SUMS.txt` from the same release:

```powershell
Get-FileHash .\Hexway-Setup-<version>.exe
```

To replace the Windows taskbar, open Settings > About > Windows taskbar.

You set Hexway up in its Settings window. To write settings by hand, or lock some of them, start from
[`config.example.ini`](./config.example.ini).

## Building from source

The source is at <https://github.com/Altervayne/hexway>. You need [Rust](https://www.rust-lang.org/tools/install) 1.85 or newer with the MSVC toolchain, and the Visual
Studio C++ build tools with a Windows SDK.
Cargo fetches the only direct dependencies, Microsoft's `windows` crates.

```powershell
cargo build                         # debug build of every program
cargo run --bin hexway              # docks a real bar on your desktop
cargo test
cargo clippy --all-targets
```

A build from source uses the same settings folders as an installed Hexway, and only one Hexway runs at a time:
quit the installed one first.

To build Setup and the programs it carries, into `target\release\bundle\<version>\` with their SHA-256 values:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\release.ps1 -Unsigned
```

## Languages

English and French. Hexway follows Windows' display language, or the one you choose in Settings. Each language
is one text file in [`locales/`](./locales).

## License

Hexway and every module (Hexpick, Hexsnap, Hexspan, Hexboard) are licensed under the **GNU Affero General
Public License v3.0 or later**. See [`LICENSE`](./LICENSE). In short: you may use, study, change and share
Hexway, and whoever shares a version of it, changed or not, shares its source under the same license.

The names and the logos of Hexway and its modules are **(c) 2026 Florian Douay, all rights reserved**, and are
not covered by the AGPL. A modified version needs names and logos of its own. See [`NOTICE`](./NOTICE).

The components Hexway is built with are listed in [`THIRD_PARTY_LICENSES.md`](./THIRD_PARTY_LICENSES.md).
