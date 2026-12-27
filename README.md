<p align="center"><img src="docs/images/icon.png" width="112" alt="GeminiBar icon"></p>
<h1 align="center">GeminiBar</h1>
<p align="center">A light taskbar and Start menu for Windows 11, made for gaming PCs.</p>

![GeminiBar](docs/images/bar.png)

GeminiBar takes the place of the taskbar, the Start menu, Alt+Tab and the quick settings. It is one small program written
in Rust: no browser engine, no account, no admin rights.

## What you get

- **Bar:** disks, memory, processor, graphics card, apps, music, AI limits, weather and clock. Drag anything to reorder it.
- **Graphics card:** load and temperature on the bar, video memory when you click it. NVIDIA cards only.
- **Music:** the song and its buttons, plus your music apps in one click. With Spotify connected, also the songs that come next.
- **Discord calls:** who is speaking, with mute, deafen and leave. Hidden between calls.
- **Start and search:** apps, Steam games, files, settings and quick sums.
- **AI limits:** how much of your Claude or Codex plan is used.
- **More:** clipboard history (<kbd>Win</kbd>+<kbd>V</kbd>), live Alt+Tab, timers, to-dos, calendar and notifications.

## It stays out of your games

When a game is full screen, the bar hides and stops reading the processor, the graphics card and sound. Steam games and games
Windows knows are found by themselves. Add others under `[games] exes` in `config.toml`.

## Install

You need Windows 11 on x64.

1. Download `geminibar.exe` from the [latest release](https://github.com/TyGlizz/geminibar/releases/latest).
2. Open your Downloads folder, right-click an empty spot and choose *Open in Terminal*.
3. To try it next to the normal taskbar, type `.\geminibar.exe --try` and press Enter. Nothing is changed.
4. To install it, type `.\geminibar.exe --install`. It then starts, and the first time it asks three short questions.
5. Turn on *Start with Windows* there, or later under *Settings → General*.

**Windows warns about the file?** GeminiBar is not signed, because a certificate costs money every year. So your browser or Windows
may say it is not commonly downloaded, or *Windows protected your PC*. If you got the file from the release page above, choose *Keep* in
the browser, and *More info → Run anyway* in Windows. If Smart App Control is on, Windows blocks unsigned programs without that choice;
please do not turn it off only for this.

To check the download, run `Get-FileHash .\geminibar.exe` in the same Terminal window and compare the result with `SHA256SUMS.txt` on the
release page. Each release is built by GitHub from the code here.

**New versions:** turn on *Settings → About → Look for new versions*. Nothing is installed until you say so.

**Remove it:** Windows *Settings → Apps → Installed apps → GeminiBar → Uninstall*. The Windows taskbar comes back.

**Taskbar missing?** A second tiny process puts the Windows taskbar back if GeminiBar ever stops. If that fails, run
`geminibar.exe --restore`.

Settings are in `%LOCALAPPDATA%\GeminiBar`.

## Discord and Spotify

Both are optional, and nothing is sent to either until you set them up. Each needs a free ID of your own, because neither lets a small
program like this one serve everybody with a single ID. *Settings → Discord and Spotify* shows the same steps, with buttons to open the
pages and copy the addresses.

**Discord calls**

1. On the [Discord developer page](https://discord.com/developers/applications), click *New Application*. Any name will do.
2. Under *OAuth2*, add `http://127.0.0.1` as the first redirect, turn on *Public Client*, and save.
3. Copy the *Application ID* from *General Information* into *Settings → Discord and Spotify*.
4. With Discord running, click *Connect Discord* and allow it.

Until Discord approves an application, it works only for its owner and up to 50 testers.

**Spotify: what plays next**

1. On the [Spotify developer dashboard](https://developer.spotify.com/dashboard), click *Create app*. Any name will do.
2. Add exactly `http://127.0.0.1:43117/callback` as the redirect URI, choose *Web API*, and save.
3. Copy the *Client ID* into *Settings → Discord and Spotify*.
4. Click *Connect Spotify* and allow it in your browser.

The owner of the app needs Spotify Premium, and up to 5 people can use it. The music player and its buttons work without any of this.

Only ever enter the ID. GeminiBar never needs a client secret, a token or your password.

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
