<p align="center"><img src="docs/images/icon.png" width="112" alt="GeminiBar icon"></p>
<h1 align="center">GeminiBar</h1>
<p align="center">A light taskbar and Start menu for Windows 11, made for gaming PCs.</p>

![GeminiBar](docs/images/bar.png)

GeminiBar takes the place of the taskbar, the Start menu, Alt+Tab and the quick settings. It is one small program written
in Rust: no browser engine, no account, no admin rights.

## What you get

- **Bar:** disks, memory, processor, graphics card, apps, music, AI limits, weather and clock. Drag anything to reorder it.
- **Graphics card:** load and temperature on the bar, video memory when you click it. NVIDIA cards only.
- **Music:** the song and its buttons for Spotify, Apple Music, browsers and every other player Windows knows, with no sign-in. What
  comes next too, from Spotify once connected and from YouTube, YouTube Music and Apple Music on the web with the extension.
- **Discord:** mute and deafen with the keys you set in Discord, or with your own ID the whole call and who is speaking.
- **Start and search:** apps, Steam games, files, settings and quick sums.
- **AI limits:** how much of your Claude or Codex plan is used.
- **More:** clipboard history (<kbd>Win</kbd>+<kbd>V</kbd>), live Alt+Tab, timers, to-dos, calendar and notifications.

## It stays out of your games

When a game is full screen, the bar hides and stops reading the processor, the graphics card and sound. Steam games and games
Windows knows are found by themselves. For any other,
right-click it on the bar and choose *Treat as a game*.

## Install

You need Windows 11 on x64.

1. Download `geminibar.exe` from the [latest release](https://github.com/TyGlizz/geminibar/releases/latest).
2. Double-click it and choose *Install*, or *Just try it* to look around first. Installing copies the one file to your programs, without
   admin rights.
3. Answer a few short questions that make it yours, or skip them. *Start with Windows* is one of them.

You can install it later under *Settings → General* too. To see it next to the normal taskbar without changing anything, right-click an
empty spot in your Downloads folder, choose *Open in Terminal* and type `.\geminibar.exe --try`.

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

## Privacy

No account, no tracking, no advertising. A fresh copy asks nothing on the internet. Each of these starts only when you turn it on, and
*Settings → Privacy* shows which are on:

| What | Whom it asks | What for |
|---|---|---|
| New versions | api.github.com, github.com, githubusercontent.com | whether there is a newer version, and the file when you click to update |
| Weather | api.open-meteo.com, geocoding-api.open-meteo.com | the place you search for, then the weather at its coordinates |
| Discord calls | discord.com, cdn.discordapp.com | signing in with your own ID, and people's pictures. The call itself comes from the Discord app on your PC |
| Spotify: what plays next | accounts.spotify.com, api.spotify.com, i.scdn.co | signing in with your own ID, the queue and its covers |
| Calendars | the addresses you add | your events |
| GitHub activity | github.com | the public page of the user you name |
| AI limits from an address | the addresses you add | your limits. Claude, Codex and T3 Code are only read on your PC |

Whoever is asked sees your internet address, as every website does. Web searches and links open in your browser.

Everything GeminiBar remembers is in `%LOCALAPPDATA%\GeminiBar`. Sign-ins to Discord and Spotify are encrypted by Windows for your user.
The rest are plain files, including what you copied (switch it off under *Settings → Privacy*) and the addresses of your calendars.

## What plays next in your browser

An optional extension for Chrome, Brave and Edge tells GeminiBar the queue of YouTube, YouTube Music and Apple Music on the web.

1. Turn on *Settings → Music → Songs from the browser*, and click *Open folder* there.
2. In your browser open `chrome://extensions` (in Brave also `brave://extensions`) and turn on *Developer mode*.
3. Click *Load unpacked* and choose the folder `extension` that GeminiBar opened. Keep it where it is.
4. Load the page with your music again.

When a new version of GeminiBar brings a new extension, press the reload button on its card in `chrome://extensions`.

It only runs on those three sites, reads the names of the songs, and passes them to GeminiBar on this PC through the browser's own way to
talk to one program. It sends nothing to the internet, and no web page or other extension can use it. The code is in
[extension](extension). A single YouTube video has no queue: then you see the one YouTube plays next, followed by its suggestions.

## Discord and Spotify

Both are optional, and nothing is sent to either until you set them up. The music player works without them, and mute and deafen work
with keys alone (see below). For the rest each needs a free ID of your own, because an ID that Discord or Spotify has not approved
works only for a few people. *Settings → Discord* and *Settings → Music* show the same steps, with buttons to open the pages and copy
the addresses.

**Discord without an ID: mute and deafen**

1. In the Discord app open *User Settings → Keybinds* and click *Add a Keybind*.
2. Choose *Toggle Mute* and record a shortcut you use nowhere else, such as Ctrl+Shift+F9. Do the same for *Toggle Deafen*.
3. Type the same shortcuts in *Settings → Discord*.

GeminiBar then only presses these keys. It cannot know whether you are muted or who is speaking.

**Discord calls, with your own ID**

1. On the [Discord developer page](https://discord.com/developers/applications), click *New Application*. Any name will do.
2. Under *OAuth2*, add `http://127.0.0.1` as the first redirect, turn on *Public Client*, and save.
3. Copy the *Application ID* from *General Information* into *Settings → Discord*.
4. With Discord running, click *Connect Discord* and allow it.

Until Discord approves an application, it works only for its owner and up to 50 testers.

**Spotify: what plays next**

1. On the [Spotify developer dashboard](https://developer.spotify.com/dashboard), click *Create app*. Any name will do.
2. Add exactly `http://127.0.0.1:43117/callback` as the redirect URI, choose *Web API*, and save.
3. Copy the *Client ID* into *Settings → Music*.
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
