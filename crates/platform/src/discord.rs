//! The call that the Discord app on this computer is in. Discord tells about every change by itself, so
//! between them this thread sleeps. Without the island nothing is opened at all.
use crate::{util, web, Post};
use smooth_core::discord::{Call, Event, Frames, Session, Token, Voice};
use smooth_core::search::encode;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Security::Cryptography::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    /// The id of the application to be, or nothing to stop.
    Follow(Option<String>),
    /// Ask for consent.
    Connect,
    Mute,
    Deafen,
    Leave,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Status {
    /// Not wanted, or Discord is not running.
    #[default]
    Off,
    /// The user has not allowed it yet. What went wrong the last time, if anything did.
    Ask(String),
    /// Discord shows its question.
    Asking,
    On,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Discord {
    pub status: Status,
    pub call: Option<Call>,
    pub mute: bool,
    pub deaf: bool,
    /// Why the last click on the microphone or the sound came to nothing.
    pub trouble: String,
}

struct Signal(HANDLE);
// An event may be set from any thread.
unsafe impl Send for Signal {}
unsafe impl Sync for Signal {}
impl Signal {
    fn new() -> Result<Signal> {
        unsafe { CreateEventW(None, false, false, None) }.map(Signal)
    }
}
impl Drop for Signal {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Sends commands, and wakes the thread for them.
#[derive(Clone)]
pub struct Remote(Option<(Sender<Cmd>, Arc<Signal>)>);
impl Remote {
    pub fn send(&self, c: Cmd) {
        if let Some((tx, wake)) = &self.0 {
            let _ = tx.send(c);
            let _ = unsafe { SetEvent(wake.0) };
        }
    }
}

pub fn start(post: Post<Discord>) -> Remote {
    let Ok(wake) = Signal::new().map(Arc::new) else { return Remote(None) };
    let (tx, rx) = channel();
    let mut w = Worker { rx, wake: wake.clone(), post, app: None, last: Discord::default(), trouble: String::new() };
    util::thread("discord", move || w.run());
    Remote(Some((tx, wake)))
}

/// How long until the next look whether Discord has been started.
const AGAIN: u32 = 15_000;
/// How long Discord may take to answer a click.
const ANSWER: Duration = Duration::from_secs(3);
/// After it hung up on us.
const LATER: u32 = 60_000;

struct Pipe {
    h: HANDLE,
    ready: Signal,
    sent: Signal,
    // Windows writes into these while a read is under way, so they must not move.
    o: Box<OVERLAPPED>,
    buf: Box<[u8; 16384]>,
    reading: bool,
    frames: Frames,
}
enum Got {
    Frame(u32, String),
    Woken,
    /// Nothing at all for as long as was asked.
    Quiet,
}
impl Pipe {
    fn open() -> Option<Pipe> {
        // Discord takes the first free number; its test versions take the next ones.
        (0..10).find_map(|n| unsafe {
            let name = HSTRING::from(format!(r"\\.\pipe\discord-ipc-{n}"));
            let h = CreateFileW(&name, GENERIC_READ.0 | GENERIC_WRITE.0, FILE_SHARE_NONE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION, None).ok()?;
            let (Ok(ready), Ok(sent)) = (Signal::new(), Signal::new()) else {
                let _ = CloseHandle(h);
                return None;
            };
            Some(Pipe { h, ready, sent, o: Default::default(), buf: Box::new([0; 16384]), reading: false, frames: Frames::default() })
        })
    }
    fn write(&mut self, kind: u32, s: &str) -> Result<()> {
        let b = Frames::pack(kind, s);
        unsafe {
            let mut o = OVERLAPPED { hEvent: self.sent.0, ..Default::default() };
            if let Err(e) = WriteFile(self.h, Some(&b), None, Some(&mut o)) {
                if e.code() != ERROR_IO_PENDING.to_hresult() {
                    return Err(e);
                }
            }
            // Never leave while Windows may still use `o` and `b`.
            if WaitForSingleObject(self.sent.0, 3000) != WAIT_OBJECT_0 {
                let _ = CancelIoEx(self.h, Some(&o));
            }
            let mut n = 0;
            GetOverlappedResult(self.h, &o, &mut n, true)
        }
    }
    /// The next message, or a command that came in the meantime.
    fn next(&mut self, wake: &Signal, ms: u32) -> Result<Got> {
        loop {
            match self.frames.take() {
                Ok(Some((k, s))) => return Ok(Got::Frame(k, s)),
                Ok(None) => {}
                Err(_) => return Err(E_FAIL.into()),
            }
            unsafe {
                if !self.reading {
                    *self.o = OVERLAPPED { hEvent: self.ready.0, ..Default::default() };
                    if let Err(e) = ReadFile(self.h, Some(&mut self.buf[..]), None, Some(&mut *self.o)) {
                        if e.code() != ERROR_IO_PENDING.to_hresult() {
                            return Err(e);
                        }
                    }
                    self.reading = true;
                }
                match WaitForMultipleObjects(&[self.ready.0, wake.0], false, ms) {
                    WAIT_TIMEOUT => return Ok(Got::Quiet),
                    WAIT_OBJECT_0 => {
                        let mut n = 0;
                        self.reading = false;
                        GetOverlappedResult(self.h, &*self.o, &mut n, true)?;
                        if n == 0 {
                            return Err(E_FAIL.into());
                        }
                        self.frames.push(&self.buf[..n as usize]);
                    }
                    WAIT_FAILED => return Err(Error::from_thread()),
                    _ => return Ok(Got::Woken),
                }
            }
        }
    }
}
impl Drop for Pipe {
    fn drop(&mut self) {
        unsafe {
            if self.reading {
                let mut n = 0;
                let _ = CancelIoEx(self.h, Some(&*self.o));
                let _ = GetOverlappedResult(self.h, &*self.o, &mut n, true);
            }
            let _ = CloseHandle(self.h);
        }
    }
}

struct Worker {
    rx: Receiver<Cmd>,
    wake: Arc<Signal>,
    post: Post<Discord>,
    app: Option<String>,
    last: Discord,
    trouble: String,
}
impl Worker {
    fn tell(&mut self, status: Status, s: &Session) {
        let d = Discord { status, call: s.call.clone(), mute: s.mute, deaf: s.deaf, trouble: self.trouble.clone() };
        if d != self.last {
            self.last = d.clone();
            (self.post)(d);
        }
    }
    fn rest(&self, ms: u32) {
        unsafe { WaitForSingleObject(self.wake.0, ms) };
    }
    fn run(&mut self) {
        loop {
            while let Ok(c) = self.rx.try_recv() {
                if let Cmd::Follow(a) = c {
                    self.app = a;
                }
            }
            let Some(app) = self.app.clone() else {
                self.tell(Status::Off, &Session::default());
                self.rest(INFINITE);
                continue;
            };
            let Some(pipe) = Pipe::open() else {
                self.tell(Status::Off, &Session::default());
                self.rest(AGAIN);
                continue;
            };
            let why = self.talk(pipe, &app);
            if self.app.as_ref() == Some(&app) {
                self.tell(if why.is_empty() { Status::Off } else { Status::Ask(why) }, &Session::default());
                self.rest(LATER.min(if self.last.status == Status::Off { AGAIN } else { LATER }));
            }
        }
    }

    /// Until Discord hangs up, or something else is wanted. Says what Discord had against it, if anything.
    fn talk(&mut self, mut pipe: Pipe, app: &str) -> String {
        let mut s = Session::default();
        let mut status = Status::Off;
        let mut verifier = String::new();
        let mut renewed = false;
        // What was asked for, when, and whether this is the second try.
        let mut asked: Option<(Voice, Instant, bool)> = None;
        // Discord does not greet programs that come back too often. Then this one waits a while.
        let (since, mut greeted) = (Instant::now(), false);
        // An id is made of digits, so it needs no escaping.
        if pipe.write(0, &format!(r#"{{"v":1,"client_id":"{app}"}}"#)).is_err() {
            return String::new();
        }
        loop {
            let mut send = vec![];
            let late = asked.is_some_and(|a| a.1.elapsed() >= ANSWER);
            let mut no = late.then(|| "Discord did not answer".to_string());
            match if late { Ok(Got::Quiet) } else { pipe.next(&self.wake, if asked.is_some() || !greeted { ANSWER.as_millis() as u32 } else { INFINITE }) } {
                Ok(Got::Quiet) if !greeted && since.elapsed() > ANSWER * 3 => return String::new(),
                Ok(Got::Quiet) => {}
                Err(_) => return String::new(),
                Ok(Got::Woken) => {
                    while let Ok(c) = self.rx.try_recv() {
                        match c {
                            Cmd::Follow(a) if a.as_deref() != Some(app) => {
                                self.app = a;
                                return String::new();
                            }
                            Cmd::Follow(_) => {}
                            Cmd::Connect if matches!(status, Status::Ask(_)) => {
                                let Some((v, challenge)) = proof() else { continue };
                                verifier = v;
                                status = Status::Asking;
                                send.push(s.authorize(app, &challenge));
                            }
                            Cmd::Connect => {}
                            _ if status != Status::On => {}
                            Cmd::Mute | Cmd::Deafen => {
                                let want = if c == Cmd::Mute { s.mute_next() } else { s.deaf_next() };
                                asked = Some((want, Instant::now(), false));
                                send.push(s.set(want));
                            }
                            Cmd::Leave => send.push(s.leave()),
                        }
                    }
                }
                // Hung up, and why.
                Ok(Got::Frame(2, m)) => return if m.contains("4000") { "Discord does not know this application ID".into() } else { String::new() },
                Ok(Got::Frame(3, m)) => {
                    if pipe.write(4, &m).is_err() {
                        return String::new();
                    }
                }
                Ok(Got::Frame(1, m)) => {
                    greeted = true;
                    let h = s.hear(&m);
                    send = h.send;
                    match h.event {
                        Some(Event::Ready) => match kept(app) {
                            Some(t) => send.push(s.authenticate(&t.access)),
                            None => status = Status::Ask(String::new()),
                        },
                        Some(Event::Code(code)) => match exchange(app, &code, &verifier) {
                            Ok(t) => send.push(s.authenticate(&t.access)),
                            Err(e) => status = Status::Ask(e),
                        },
                        Some(Event::SignedIn) => {
                            status = Status::On;
                        }
                        Some(Event::Heeded) => {
                            asked = None;
                            self.trouble.clear();
                        }
                        Some(Event::Refused(cmd, why)) if cmd == "SET_VOICE_SETTINGS" => no = Some(why),
                        Some(Event::Refused(cmd, why)) if cmd == "AUTHENTICATE" => match read(FILE).filter(|_| !renewed).and_then(|t| renew(app, &t)) {
                            Some(t) => {
                                renewed = true;
                                send.push(s.authenticate(&t.access));
                            }
                            None => {
                                forget(FILE);
                                status = Status::Ask(why);
                            }
                        },
                        Some(Event::Refused(cmd, why)) if cmd == "AUTHORIZE" => {
                            // Discord says "missing" when the application lists no address at all.
                            let unlisted = why.contains("redirect_uri");
                            status = Status::Ask(if unlisted { format!("Add {REDIRECT} under OAuth2 > Redirects on Discord's developer page, and save") } else { why })
                        }
                        _ => {}
                    }
                }
                Ok(Got::Frame(..)) => {}
            }
            if let (Some(why), Some((want, _, again))) = (no, asked) {
                note(&format!("{want:?}: {why}"));
                if again {
                    asked = None;
                    self.trouble = why;
                    if late {
                        // Nobody is at the other end any more.
                        return String::new();
                    }
                } else {
                    asked = Some((want, Instant::now(), true));
                    send.push(s.set(want));
                }
            }
            if send.iter().any(|m| pipe.write(1, m).is_err()) {
                return String::new();
            }
            self.tell(status.clone(), &s);
        }
    }
}

const TOKENS: &str = "https://discord.com/api/oauth2/token";
/// The address the application has to list. Nothing is ever sent there.
const REDIRECT: &str = "http://127.0.0.1";

/// A one-time secret and what it is recognised by, so that only this program can use the answer.
pub(crate) fn proof() -> Option<(String, String)> {
    let (mut raw, mut sum) = ([0u8; 32], [0u8; 32]);
    unsafe { BCryptGenRandom(None, &mut raw, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok().ok()?;
    let v = base64(&raw);
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, v.as_bytes(), &mut sum) }.ok().ok()?;
    Some((v, base64(&sum)))
}
/// The kind for addresses, without padding.
fn base64(b: &[u8]) -> String {
    const SET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for c in b.chunks(3) {
        let n = c.iter().fold(0u32, |n, x| n << 8 | *x as u32) << (8 * (3 - c.len()));
        (0..=c.len()).for_each(|i| out.push(SET[(n >> (18 - 6 * i) & 63) as usize] as char));
    }
    out
}

fn exchange(app: &str, code: &str, verifier: &str) -> std::result::Result<Token, String> {
    let body = format!("client_id={app}&grant_type=authorization_code&code={}&code_verifier={verifier}&redirect_uri={}", encode(code), encode(REDIRECT));
    let (status, answer) = web::post(TOKENS, &body).map_err(|e| e.message())?;
    let t = Token::answer(app, &answer, util::now()).ok_or_else(|| format!("Discord did not accept the sign-in ({status}). Turn on Public Client and add {REDIRECT} as a redirect"))?;
    keep(FILE, &t);
    Ok(t)
}
fn renew(app: &str, t: &Token) -> Option<Token> {
    let body = format!("client_id={app}&grant_type=refresh_token&refresh_token={}", encode(&t.refresh));
    let t = Token::answer(app, &web::post(TOKENS, &body).ok()?.1, util::now())?;
    keep(FILE, &t);
    Some(t)
}
/// The one from the last time, renewed if it is about to end.
fn kept(app: &str) -> Option<Token> {
    let t = read(FILE).filter(|t| t.app == app)?;
    if t.until - util::now() > 3600 {
        return Some(t);
    }
    renew(app, &t).or(Some(t))
}

/// Kept for finding out later what went wrong.
fn note(why: &str) {
    use std::io::Write;
    let path = util::data_dir().join("discord.txt");
    let long = path.metadata().is_ok_and(|m| m.len() > 32 << 10);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).write(true).append(!long).truncate(long).open(path) {
        let _ = writeln!(f, "{} {why}", util::now());
    }
}

const FILE: &str = "discord.key";
fn file(name: &str) -> PathBuf {
    util::data_dir().join(name)
}
/// Only this user of Windows can read it.
pub(crate) fn keep(name: &str, t: &Token) {
    if let Some(b) = seal(t.write().as_bytes(), true) {
        let _ = smooth_core::store::write_atomic(&file(name), &b);
    }
}
pub(crate) fn read(name: &str) -> Option<Token> {
    Token::read(std::str::from_utf8(&seal(&std::fs::read(file(name)).ok()?, false)?).ok()?)
}
pub(crate) fn forget(name: &str) {
    let _ = std::fs::remove_file(file(name));
}
fn seal(b: &[u8], lock: bool) -> Option<Vec<u8>> {
    unsafe {
        let from = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as _ };
        let mut to = CRYPT_INTEGER_BLOB::default();
        if lock {
            CryptProtectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to).ok()?;
        } else {
            CryptUnprotectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to).ok()?;
        }
        let v = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(to.pbData as _)));
        Some(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn base64_is_the_kind_for_addresses() {
        for (a, b) in [("", ""), ("f", "Zg"), ("fo", "Zm8"), ("foo", "Zm9v"), ("foob", "Zm9vYg")] {
            assert_eq!(base64(a.as_bytes()), b);
        }
        assert_eq!(base64(&[0xfb, 0xff]), "-_8");
    }
    #[test]
    fn a_proof_is_new_every_time() {
        let (a, b) = (proof().unwrap(), proof().unwrap());
        assert!(a.0 != b.0 && a.0.len() == 43 && a.1.len() == 43);
    }
    #[test]
    fn what_is_sealed_opens_again() {
        let s = seal(b"secret", true).unwrap();
        assert!(!s.windows(6).any(|w| w == b"secret"));
        assert_eq!(seal(&s, false).unwrap(), b"secret");
        assert!(seal(b"not sealed", false).is_none());
    }
}
