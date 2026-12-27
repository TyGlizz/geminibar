//! What Spotify plays next. Windows only knows the current song, so this asks Spotify itself: when the list is
//! looked at, and when the song changes while it is. Otherwise nothing is sent.
use crate::discord::{forget, keep, proof, read};
use crate::{util, web, Post};
use smooth_core::discord::Token;
use smooth_core::search::encode;
use smooth_core::spotify::{answer, queue, Song};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    /// The id of the application to be, or nothing to stop.
    Follow(Option<String>),
    /// Ask for consent, in the browser.
    Connect,
    Look,
    /// Forget who has signed in.
    SignOut,
    /// Go on to the song that is this many further.
    Skip(usize),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Status {
    #[default]
    Off,
    /// The user has not allowed it yet. What went wrong the last time, if anything did.
    Ask(String),
    /// The browser shows the question.
    Asking,
    On,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spotify {
    pub status: Status,
    pub next: Vec<Song>,
    /// The song it plays by its own word.
    pub now: String,
}

pub fn start(post: Post<Spotify>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let mut w = Worker { rx, post, app: None, token: None, now: Spotify::default(), playing: String::new() };
    util::thread("spotify", move || w.run());
    tx
}

const FILE: &str = "spotify.key";
const TOKENS: &str = "https://accounts.spotify.com/api/token";
const PLAYER: &str = "https://api.spotify.com/v1/me/player";
/// Where the browser brings the answer. Only this computer can reach it, and only while the question is open.
const PORT: u16 = 43117;
const REDIRECT: &str = "http://127.0.0.1:43117/callback";
const SCOPES: &str = "user-read-playback-state user-modify-playback-state";
/// How long the question stays open.
const PATIENCE: Duration = Duration::from_secs(180);
/// Spotify's servers hear of a new song a little later than this computer.
const SETTLE: Duration = Duration::from_millis(900);
/// The furthest a click can go: Spotify never tells more songs than this.
const FAR: usize = 20;

struct Worker {
    rx: Receiver<Cmd>,
    post: Post<Spotify>,
    app: Option<String>,
    token: Option<Token>,
    now: Spotify,
    /// For the next report.
    playing: String,
}
impl Worker {
    fn tell(&mut self, status: Status, next: Vec<Song>) {
        let s = Spotify { status, next, now: std::mem::take(&mut self.playing) };
        if s != self.now {
            self.now = s.clone();
            (self.post)(s);
        }
    }
    fn run(&mut self) {
        let mut waiting: Option<Cmd> = None;
        loop {
            let Some(c) = waiting.take().or_else(|| self.rx.recv().ok()) else { return };
            match c {
                Cmd::Follow(a) => self.follow(a),
                Cmd::SignOut => {
                    forget(FILE);
                    self.follow(self.app.clone());
                }
                Cmd::Connect if matches!(self.now.status, Status::Ask(_)) => waiting = self.connect(),
                Cmd::Look if self.token.is_some() => {
                    // One answer is enough for several questions in a row.
                    let until = Instant::now() + SETTLE;
                    loop {
                        match self.rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                            Ok(Cmd::Look) => {}
                            Ok(c) => {
                                waiting = Some(c);
                                break;
                            }
                            Err(RecvTimeoutError::Timeout) => break,
                            Err(RecvTimeoutError::Disconnected) => return,
                        }
                    }
                    self.look();
                }
                Cmd::Skip(n) if self.token.is_some() => {
                    for _ in 0..n.min(FAR) {
                        if !matches!(self.ask("/next", true), Some((200..=299, _))) {
                            break;
                        }
                    }
                    std::thread::sleep(SETTLE);
                    self.look();
                }
                _ => {}
            }
        }
    }
    fn follow(&mut self, a: Option<String>) {
        self.token = a.as_ref().and_then(|a| read(FILE).filter(|t| t.app == *a));
        let status = match (&a, &self.token) {
            (None, _) => Status::Off,
            (_, None) => Status::Ask(String::new()),
            _ => Status::On,
        };
        self.app = a;
        self.tell(status, vec![]);
    }
    fn look(&mut self) {
        match self.ask("/queue", false) {
            Some((200, body)) => {
                if let Some(q) = queue(&body) {
                    self.playing = smooth_core::spotify::now(&body);
                    self.tell(Status::On, q);
                }
            }
            // Nothing is playing anywhere.
            Some((204, _)) => self.tell(Status::On, vec![]),
            Some((403, _)) => self.tell(Status::Ask("Spotify needs Premium for this".into()), vec![]),
            // Too often, or no connection: what is shown stays until the next look.
            _ => {}
        }
    }
    /// `None` without an answer, or when the consent is gone.
    fn ask(&mut self, path: &str, post: bool) -> Option<(u32, String)> {
        let url = format!("{PLAYER}{path}");
        for again in [false, true] {
            let t = self.token.clone()?;
            if again || t.until - util::now() < 60 {
                self.renew(&t)?;
            }
            let r = web::authorized(&url, &self.token.as_ref()?.access, post).ok()?;
            if r.0 != 401 {
                return Some(r);
            }
        }
        None
    }
    fn renew(&mut self, old: &Token) -> Option<()> {
        let body = format!("client_id={}&grant_type=refresh_token&refresh_token={}", old.app, encode(&old.refresh));
        let (code, text) = web::post(TOKENS, &body).ok()?;
        match Token::answer(&old.app, &text, util::now()) {
            Some(mut t) => {
                // Without a new one the old one stays good.
                if t.refresh.is_empty() {
                    t.refresh = old.refresh.clone();
                }
                keep(FILE, &t);
                self.token = Some(t);
                Some(())
            }
            // Only a clear no ends it, not a server that is having a bad day.
            None => {
                if code == 400 {
                    forget(FILE);
                    self.token = None;
                    self.tell(Status::Ask(String::new()), vec![]);
                }
                None
            }
        }
    }

    /// Hands back a command that came in the meantime and ends the question.
    fn connect(&mut self) -> Option<Cmd> {
        let app = self.app.clone()?;
        let refused = |w: &mut Self, why: String| w.tell(Status::Ask(why), vec![]);
        let (Some((verifier, challenge)), Some((state, _))) = (proof(), proof()) else { return None };
        let door = match TcpListener::bind((Ipv4Addr::LOCALHOST, PORT)) {
            Ok(d) => d,
            Err(_) => {
                refused(self, format!("Another program is using port {PORT}"));
                return None;
            }
        };
        let _ = door.set_nonblocking(true);
        let url = format!(
            "https://accounts.spotify.com/authorize?client_id={app}&response_type=code&redirect_uri={}&scope={}&state={state}&code_challenge_method=S256&code_challenge={challenge}",
            encode(REDIRECT),
            encode(SCOPES)
        );
        if !util::open(&url) {
            refused(self, "The browser did not open".into());
            return None;
        }
        self.tell(Status::Asking, vec![]);
        let until = Instant::now() + PATIENCE;
        while Instant::now() < until {
            match self.rx.recv_timeout(Duration::from_millis(200)) {
                Ok(c @ Cmd::Follow(_)) => {
                    if c != Cmd::Follow(Some(app.clone())) {
                        return Some(c);
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return None,
                _ => {}
            }
            let Ok((mut guest, _)) = door.accept() else { continue };
            let _ = guest.set_nonblocking(false);
            let _ = guest.set_read_timeout(Some(Duration::from_secs(2)));
            let _ = guest.set_write_timeout(Some(Duration::from_secs(2)));
            let mut b = [0u8; 4096];
            let n = guest.read(&mut b).unwrap_or(0);
            let heard = answer(&String::from_utf8_lossy(&b[..n]), &state);
            let (code, text) = match &heard {
                Some(Ok(_)) => ("200 OK", "Spotify is connected to GeminiBar. You can close this page."),
                Some(Err(_)) => ("200 OK", "Spotify was not connected. You can close this page."),
                None => ("404 Not Found", ""),
            };
            let _ = write!(guest, "HTTP/1.1 {code}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len());
            match heard {
                None => continue,
                Some(Err(e)) => refused(self, if e == "access_denied" { "It was not allowed".into() } else { e }),
                Some(Ok(code)) => {
                    let body = format!("client_id={app}&grant_type=authorization_code&code={}&code_verifier={verifier}&redirect_uri={}", encode(&code), encode(REDIRECT));
                    match web::post(TOKENS, &body).ok().and_then(|(_, t)| Token::answer(&app, &t, util::now())) {
                        Some(t) => {
                            keep(FILE, &t);
                            self.token = Some(t);
                            self.tell(Status::On, vec![]);
                            self.look();
                        }
                        None => refused(self, "Spotify did not accept the sign-in".into()),
                    }
                }
            }
            return None;
        }
        refused(self, "No answer came from the browser".into());
        None
    }
}
