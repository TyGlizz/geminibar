<p align="center"><img src="docs/images/icon.png" width="112" alt="GeminiBar icon"></p>
<h1 align="center">GeminiBar</h1>
<p align="center">A light taskbar and Start menu for Windows 11, made for gaming PCs.</p>

![GeminiBar](docs/images/bar.png)

GeminiBar takes the place of the taskbar, the Start menu, Alt+Tab and the quick settings. It is one small program written
in Rust: no browser engine, no account, no admin rights.

## What you get

- **Bar:** disks, memory, processor, graphics card, apps, music, AI limits, weather and clock. Drag anything to reorder it.
- **Graphics card:** load and temperature on the bar, video memory when you click it. NVIDIA cards only.
- **Music:** the song and its buttons, plus your music apps in one click.
- **Start and search:** apps, Steam games, files, settings and quick sums.
- **AI limits:** how much of your Claude or Codex plan is used.
- **More:** clipboard history (<kbd>Win</kbd>+<kbd>V</kbd>), live Alt+Tab, timers, to-dos, calendar and notifications.

## It stays out of your games

When a game is full screen, the bar hides and stops reading the processor, the graphics card and sound. Steam games and games
Windows knows are found by themselves. Add others under `[games] exes` in `config.toml`.

## Install

You need Windows 11 on x64.

1. Download `geminibar.exe` from [Releases](https://github.com/TyGlizz/geminibar/releases). The repository is private, so you
   need to be invited, or to get the file and the source code from the person who gave it to you.
2. To try it next to the normal taskbar, run `geminibar.exe --try`. Nothing is changed.
3. To install it, run `geminibar.exe --install`.
4. Turn on *Settings → General → Start with Windows*.

The file is not signed, so Windows may warn about it.

**Remove it:** Windows *Settings → Apps → Installed apps → GeminiBar → Uninstall*. The Windows taskbar comes back.

**Taskbar missing?** A second tiny process puts the Windows taskbar back if GeminiBar ever stops. If that fails, run
`geminibar.exe --restore`.

Settings are in `%LOCALAPPDATA%\GeminiBar`.

## Build it yourself

Get [Rust](https://rustup.rs) and the Visual Studio C++ build tools, then:

```
cargo test --workspace --locked
cargo build --release --locked -p smooth-shell
```

The program is `target\release\geminibar.exe`. To bring in a new version of Smooth, merge it and run `python tools/rebrand.py`.

## Credits and license

GeminiBar is a changed version of [Smooth](https://github.com/fursonek/smooth) by fursonek and the Smooth contributors, who made
nearly all of it. It is not the official version, so please do not report GeminiBar problems to them.

Licensed under the [GNU GPL v3.0](LICENSE), like Smooth. If you pass GeminiBar on, pass on the source code and this license too.
GeminiBar is not connected to Google.
