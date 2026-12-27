//! What a page in the browser plays next. Our extension reads it there. The browser itself starts this program a second time
//! to pass it on, and only for that extension, so no web page and no other extension can talk to us:
//!
//! ```text
//! page → extension → browser → geminibar chrome-extension://… → pipe → the bar
//! ```
//! Nothing of this exists until it is switched on, and nothing of it goes online.
use crate::pipe::{Got, Pipe, Signal};
use crate::{util, Post};
use smooth_core::upnext::{self, Queue};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::*;

/// The extension's own address. It follows from the `key` in its manifest.
const ORIGIN: &str = "chrome-extension://dlbcdkbbcfojcfoghonfilboeallpepo/";
const NAME: &str = "io.github.tyglizz.geminibar";
/// Where the browsers look for programs their extensions may start.
const BROWSERS: [&str; 5] = [r"Google\Chrome", r"BraveSoftware\Brave-Browser", r"Microsoft\Edge", "Vivaldi", "Chromium"];
const FILES: [(&str, &str); 4] = [
    ("manifest.json", include_str!("../../../extension/manifest.json")),
    ("background.js", include_str!("../../../extension/background.js")),
    ("content.js", include_str!("../../../extension/content.js")),
    ("apple.js", include_str!("../../../extension/apple.js")),
];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Browser {
    /// The extension is there.
    pub on: bool,
    pub queue: Option<Queue>,
}

/// Every data folder has its own.
fn pipe() -> String {
    let id = util::data_dir().to_string_lossy().to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    format!(r"\\.\pipe\GeminiBar-queue-{id:016x}")
}

/// Tell the browsers about this program, or take that back.
pub fn register(on: bool) {
    let file = util::data_dir().join("browser.json");
    let key = |b: &str| format!(r"Software\{b}\NativeMessagingHosts\{NAME}");
    if !on {
        BROWSERS.iter().for_each(|b| util::reg_delete_tree(HKEY_CURRENT_USER, &key(b)));
        let _ = std::fs::remove_file(file);
        return;
    }
    let exe = std::env::current_exe().unwrap_or_default();
    let text = serde_json::json!({ "name": NAME, "description": "GeminiBar", "path": exe, "type": "stdio", "allowed_origins": [ORIGIN] }).to_string();
    if smooth_core::store::write_atomic(&file, text.as_bytes()).is_ok() {
        for b in BROWSERS {
            let _ = util::reg_set_text(HKEY_CURRENT_USER, &key(b), "", &file.to_string_lossy());
        }
    }
    // A new version brings its own extension along, for those who have it already.
    if folder().is_dir() {
        let _ = unpack();
    }
}
fn folder() -> PathBuf {
    util::data_dir().join("extension")
}
/// Put the extension into a folder the browser can load it from.
pub fn unpack() -> std::io::Result<PathBuf> {
    let dir = folder();
    std::fs::create_dir_all(&dir)?;
    for (name, text) in FILES {
        if std::fs::read_to_string(dir.join(name)).ok().as_deref() != Some(text) {
            std::fs::write(dir.join(name), text)?;
        }
    }
    Ok(dir)
}

enum Cmd {
    Play(String),
    Stop,
}
/// The bar's end. Dropping it ends the thread.
pub struct Remote(Sender<Cmd>, Arc<Signal>);
impl Remote {
    fn send(&self, c: Cmd) {
        let _ = self.0.send(c);
        let _ = unsafe { SetEvent(self.1 .0) };
    }
    pub fn play(&self, i: usize, title: &str) {
        self.send(Cmd::Play(upnext::play(i, title)));
    }
}
impl Drop for Remote {
    fn drop(&mut self) {
        self.send(Cmd::Stop);
    }
}

pub fn start(post: Post<Browser>) -> Option<Remote> {
    let wake = Arc::new(Signal::new().ok()?);
    let (tx, rx) = channel();
    let own = wake.clone();
    util::thread("browser", move || listen(&rx, &own, &post));
    Some(Remote(tx, wake))
}
fn listen(rx: &Receiver<Cmd>, wake: &Signal, post: &Post<Browser>) {
    let me = std::env::current_exe().ok().and_then(|p| p.canonicalize().ok());
    let mut stop = false;
    while !stop {
        let mut pipe = match Pipe::serve(&pipe(), wake) {
            Ok(Some(p)) => p,
            Ok(None) => {
                stop = rx.try_iter().any(|c| matches!(c, Cmd::Stop));
                continue;
            }
            Err(_) => {
                // Another copy has the name, or the last guest is still leaving.
                unsafe { WaitForSingleObject(wake.0, 5000) };
                stop = rx.try_iter().any(|c| matches!(c, Cmd::Stop));
                continue;
            }
        };
        // Only the copy of this program that a browser has started.
        if me.is_none() || pipe.guest().and_then(|p| p.canonicalize().ok()) != me {
            continue;
        }
        post(Browser { on: true, queue: None });
        while !stop {
            match pipe.next(wake, INFINITE) {
                Ok(Got::Frame(1, m)) => post(Browser { on: true, queue: upnext::read(&m) }),
                Ok(Got::Woken) => {
                    for c in rx.try_iter() {
                        match c {
                            Cmd::Play(m) => drop(pipe.write(1, &m)),
                            Cmd::Stop => stop = true,
                        }
                    }
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
        post(Browser::default());
    }
}

/// Longer than any queue. What the browser sends is a length of four bytes and then the text.
const LONGEST: usize = 4 << 20;
fn message(from: &mut impl Read) -> Option<String> {
    let mut n = [0u8; 4];
    from.read_exact(&mut n).ok()?;
    let n = u32::from_le_bytes(n) as usize;
    if n > LONGEST {
        return None;
    }
    let mut b = vec![0; n];
    from.read_exact(&mut b).ok()?;
    String::from_utf8(b).ok()
}
/// The copy the browser starts. It passes on what it hears, both ways, and ends with the browser or the bar.
pub fn host(origin: &str) -> i32 {
    if origin.trim_end_matches('/') != ORIGIN.trim_end_matches('/') {
        return 1;
    }
    let (Some(mut pipe), Ok(wake)) = (Pipe::open(&pipe()), Signal::new().map(Arc::new)) else { return 2 };
    let (tx, rx) = channel::<Option<String>>();
    let bell = wake.clone();
    util::thread("browser", move || {
        let mut from = std::io::stdin().lock();
        loop {
            let m = message(&mut from);
            let over = m.is_none();
            let _ = tx.send(m);
            let _ = unsafe { SetEvent(bell.0) };
            if over {
                return;
            }
        }
    });
    // Holds almost nothing in memory while it waits.
    let _ = unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
    let mut to = std::io::stdout().lock();
    loop {
        match pipe.next(&wake, INFINITE) {
            Ok(Got::Frame(1, m)) => {
                let whole = [&(m.len() as u32).to_le_bytes()[..], m.as_bytes()].concat();
                if to.write_all(&whole).and_then(|_| to.flush()).is_err() {
                    return 0;
                }
            }
            Ok(Got::Woken) => {
                for m in rx.try_iter() {
                    match m {
                        Some(m) if pipe.write(1, &m).is_ok() => {}
                        _ => return 0,
                    }
                }
            }
            Ok(_) => {}
            Err(_) => return 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn messages_of_the_browser() {
        let mut b = &b"\x02\0\0\0{}\x01\0\0\0"[..];
        assert_eq!(message(&mut b).as_deref(), Some("{}"));
        assert_eq!(message(&mut b), None, "cut off");
        assert_eq!(message(&mut &b"\xff\xff\xff\xff{}"[..]), None, "too long");
        assert_eq!(message(&mut &b"\x01\0\0\0\xff"[..]), None, "no text");
    }
    #[test]
    fn only_our_extension() {
        assert_eq!(host("chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/"), 1);
        let v: serde_json::Value = serde_json::from_str(FILES[0].1).unwrap();
        let sites: Vec<_> = v["content_scripts"].as_array().unwrap().iter().flat_map(|c| c["matches"].as_array().unwrap()).filter_map(|m| m.as_str()).collect();
        assert_eq!(sites, ["https://www.youtube.com/*", "https://music.youtube.com/*", "https://music.apple.com/*", "https://music.apple.com/*"]);
        assert_eq!(v["permissions"], serde_json::json!(["nativeMessaging"]));
        assert!(v.get("host_permissions").is_none() && v.get("externally_connectable").is_none());
        assert_eq!(v["version"], env!("CARGO_PKG_VERSION"));
    }
    #[test]
    fn both_ends_meet() {
        use std::sync::Mutex;
        let name = format!(r"\\.\pipe\GeminiBar-test-{}", std::process::id());
        let (a, b) = (name.clone(), name);
        let got = Arc::new(Mutex::new(None));
        let to = got.clone();
        let t = std::thread::spawn(move || {
            let mut p = Pipe::serve(&a, &Signal::new().unwrap()).unwrap().unwrap();
            assert_eq!(p.guest().and_then(|p| p.canonicalize().ok()), std::env::current_exe().unwrap().canonicalize().ok());
            let Ok(Got::Frame(1, m)) = p.next(&Signal::new().unwrap(), 5000) else { panic!() };
            *to.lock().unwrap() = Some(m);
            p.write(1, "back").unwrap();
            // Until the other end is gone.
            assert!(p.next(&Signal::new().unwrap(), 5000).is_err());
        });
        let once = |_| {
            std::thread::sleep(std::time::Duration::from_millis(20));
            Pipe::open(&b)
        };
        let mut p = (0..100).find_map(once).unwrap();
        p.write(1, "there").unwrap();
        assert!(matches!(p.next(&Signal::new().unwrap(), 5000), Ok(Got::Frame(1, m)) if m == "back"));
        drop(p);
        t.join().unwrap();
        assert_eq!(got.lock().unwrap().as_deref(), Some("there"));
    }
    #[test]
    fn a_pipe_that_is_not_wanted_any_more() {
        let wake = Signal::new().unwrap();
        unsafe { SetEvent(wake.0) }.unwrap();
        assert!(Pipe::serve(&format!(r"\\.\pipe\GeminiBar-test-stop-{}", std::process::id()), &wake).unwrap().is_none());
    }
}
