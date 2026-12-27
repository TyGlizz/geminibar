//! What the Discord app on this computer tells about a call. Only the words; the pipe is in the platform.
use serde_json::{json, Value};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Person {
    pub id: String,
    pub name: String,
    /// Address of the picture.
    pub face: String,
    pub muted: bool,
    pub deaf: bool,
    pub speaking: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Call {
    pub id: String,
    pub name: String,
    pub server: String,
    /// Address of the server's picture; empty without one.
    pub icon: String,
    pub people: Vec<Person>,
}
impl Call {
    pub fn speaking(&self) -> impl Iterator<Item = &Person> {
        self.people.iter().filter(|p| p.speaking)
    }
    /// Who is speaking, short enough for the bar.
    pub fn speakers(&self) -> Option<String> {
        let v: Vec<_> = self.speaking().map(|p| p.name.as_str()).collect();
        match v[..] {
            [] => None,
            [a] => Some(a.into()),
            [a, b] => Some(format!("{a} and {b}")),
            [a, ..] => Some(format!("{a} and {} more", v.len() - 1)),
        }
    }
}

/// One of the two things that can be set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Voice {
    Mute(bool),
    Deaf(bool),
}

/// Something the connection has to act on.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Ready,
    /// Consent was given; this is to be exchanged for a token.
    Code(String),
    SignedIn,
    /// The microphone or the sound was set as asked.
    Heeded,
    /// The command that failed, and why.
    Refused(String, String),
}

/// What came of one message.
#[derive(Debug, Default, PartialEq)]
pub struct Heard {
    /// To be sent back.
    pub send: Vec<String>,
    pub event: Option<Event>,
}

/// One conversation with Discord.
#[derive(Debug, Default)]
pub struct Session {
    pub me: String,
    pub call: Option<Call>,
    pub mute: bool,
    pub deaf: bool,
    count: u64,
}

const IN_CALL: [&str; 5] = ["VOICE_STATE_CREATE", "VOICE_STATE_UPDATE", "VOICE_STATE_DELETE", "SPEAKING_START", "SPEAKING_STOP"];

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}
fn on(v: &Value) -> bool {
    v.as_bool().unwrap_or(false)
}
/// Ids end up in addresses, so nothing but what they are made of.
fn plain(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn person(v: &Value) -> Option<Person> {
    let (user, state) = (&v["user"], &v["voice_state"]);
    let id = text(&user["id"]);
    if !plain(&id) {
        return None;
    }
    let name = [&v["nick"], &user["global_name"], &user["username"]].into_iter().map(text).find(|n| !n.trim().is_empty()).unwrap_or_default();
    let face = match user["avatar"].as_str().filter(|a| plain(a)) {
        Some(a) => format!("https://cdn.discordapp.com/avatars/{id}/{a}.png?size=64"),
        None => format!("https://cdn.discordapp.com/embed/avatars/{}.png", (id.parse::<u64>().unwrap_or(0) >> 22) % 6),
    };
    let either = |a, b| on(&state[a]) || on(&state[b]);
    Some(Person { id, name, face, muted: either("mute", "self_mute"), deaf: either("deaf", "self_deaf"), speaking: false })
}

impl Session {
    pub fn ask(&mut self, cmd: &str, args: Value) -> String {
        self.count += 1;
        json!({ "cmd": cmd, "args": args, "nonce": self.count.to_string() }).to_string()
    }
    fn follow(&mut self, evt: &str, args: Value, begin: bool) -> String {
        self.count += 1;
        json!({ "cmd": if begin { "SUBSCRIBE" } else { "UNSUBSCRIBE" }, "evt": evt, "args": args, "nonce": self.count.to_string() }).to_string()
    }
    /// Over the pipe Discord takes the first address the application lists, and refuses a request that names one.
    /// Ask the user for consent. `challenge` ties the answer to this program, so that no secret is needed.
    pub fn authorize(&mut self, app: &str, challenge: &str) -> String {
        self.ask("AUTHORIZE", json!({ "client_id": app, "response_type": "code", "scopes": ["rpc", "identify"], "code_challenge": challenge, "code_challenge_method": "S256" }))
    }
    pub fn authenticate(&mut self, token: &str) -> String {
        self.ask("AUTHENTICATE", json!({ "access_token": token }))
    }
    /// What a click on the microphone asks for. Turning it on ends being deaf too: Discord sees to that.
    pub fn mute_next(&self) -> Voice {
        Voice::Mute(!(self.mute || self.deaf))
    }
    pub fn deaf_next(&self) -> Voice {
        Voice::Deaf(!self.deaf)
    }
    /// Only ever one of the two. With "mute: false" beside it, Discord drops "deaf: true" without a word.
    pub fn set(&mut self, v: Voice) -> String {
        let args = match v {
            Voice::Mute(on) => json!({ "mute": on }),
            Voice::Deaf(on) => json!({ "deaf": on }),
        };
        self.ask("SET_VOICE_SETTINGS", args)
    }
    pub fn leave(&mut self) -> String {
        self.ask("SELECT_VOICE_CHANNEL", json!({ "channel_id": null }))
    }

    fn enter(&mut self, d: &Value) -> Vec<String> {
        let mut out = vec![];
        let was = self.call.take();
        let id = text(&d["id"]);
        if let Some(c) = was.as_ref().filter(|c| c.id != id) {
            for e in IN_CALL {
                out.push(self.follow(e, json!({ "channel_id": c.id }), false));
            }
        }
        if id.is_empty() {
            return out;
        }
        let same = was.as_ref().is_some_and(|c| c.id == id);
        let mut people: Vec<Person> = d["voice_states"].as_array().into_iter().flatten().filter_map(person).collect();
        if let Some(c) = was.as_ref().filter(|_| same) {
            for p in &mut people {
                p.speaking = c.people.iter().any(|q| q.id == p.id && q.speaking);
            }
        }
        let name = Some(text(&d["name"])).filter(|n| !n.is_empty()).unwrap_or("Call".into());
        let (server, icon) = was.filter(|_| same).map(|c| (c.server, c.icon)).unwrap_or_default();
        self.call = Some(Call { id: id.clone(), name, server, icon, people });
        if !same {
            for e in IN_CALL {
                out.push(self.follow(e, json!({ "channel_id": id }), true));
            }
            let guild = text(&d["guild_id"]);
            if !guild.is_empty() {
                out.push(self.ask("GET_GUILD", json!({ "guild_id": guild })));
            }
        }
        out
    }

    pub fn hear(&mut self, message: &str) -> Heard {
        let mut h = Heard::default();
        let Ok(v) = serde_json::from_str::<Value>(message) else { return h };
        let (cmd, evt, d) = (text(&v["cmd"]), text(&v["evt"]), &v["data"]);
        if evt == "ERROR" {
            h.event = Some(Event::Refused(cmd, text(&d["message"])));
            return h;
        }
        match (cmd.as_str(), evt.as_str()) {
            ("DISPATCH", "READY") => h.event = Some(Event::Ready),
            ("AUTHORIZE", _) => h.event = Some(Event::Code(text(&d["code"]))),
            ("AUTHENTICATE", _) => {
                self.me = text(&d["user"]["id"]);
                h.event = Some(Event::SignedIn);
                h.send = vec![
                    self.follow("VOICE_CHANNEL_SELECT", json!({}), true),
                    self.follow("VOICE_SETTINGS_UPDATE", json!({}), true),
                    self.ask("GET_VOICE_SETTINGS", json!({})),
                    self.ask("GET_SELECTED_VOICE_CHANNEL", json!({})),
                ];
            }
            ("GET_SELECTED_VOICE_CHANNEL", _) => h.send = self.enter(d),
            ("DISPATCH", "VOICE_CHANNEL_SELECT") => {
                if d["channel_id"].is_string() {
                    h.send = vec![self.ask("GET_SELECTED_VOICE_CHANNEL", json!({}))];
                } else {
                    h.send = self.enter(&Value::Null);
                }
            }
            ("GET_VOICE_SETTINGS" | "SET_VOICE_SETTINGS", _) | ("DISPATCH", "VOICE_SETTINGS_UPDATE") => {
                self.deaf = d["deaf"].as_bool().unwrap_or(self.deaf);
                self.mute = d["mute"].as_bool().unwrap_or(self.mute);
                h.event = (cmd == "SET_VOICE_SETTINGS").then_some(Event::Heeded);
            }
            ("GET_GUILD", _) => {
                if let Some(c) = &mut self.call {
                    c.server = text(&d["name"]);
                    c.icon = text(&d["icon_url"]);
                }
            }
            ("DISPATCH", "VOICE_STATE_CREATE" | "VOICE_STATE_UPDATE") => {
                if let (Some(c), Some(mut p)) = (&mut self.call, person(d)) {
                    match c.people.iter_mut().find(|q| q.id == p.id) {
                        Some(q) => {
                            p.speaking = q.speaking && !p.muted;
                            *q = p;
                        }
                        None => c.people.push(p),
                    }
                }
            }
            ("DISPATCH", "VOICE_STATE_DELETE") => {
                let id = text(&d["user"]["id"]);
                if let Some(c) = &mut self.call {
                    c.people.retain(|p| p.id != id);
                }
            }
            ("DISPATCH", "SPEAKING_START" | "SPEAKING_STOP") => {
                let id = text(&d["user_id"]);
                if let Some(p) = self.call.iter_mut().flat_map(|c| &mut c.people).find(|p| p.id == id) {
                    p.speaking = evt == "SPEAKING_START";
                }
            }
            _ => {}
        }
        h
    }
}

/// What lets the program back in without asking again. Kept encrypted.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Token {
    /// The application it was given to.
    pub app: String,
    pub access: String,
    pub refresh: String,
    /// Seconds since 1970.
    pub until: i64,
}
impl Token {
    /// The answer of Discord's server.
    pub fn answer(app: &str, body: &str, now: i64) -> Option<Token> {
        let v: Value = serde_json::from_str(body).ok()?;
        let access = text(&v["access_token"]);
        (!access.is_empty()).then(|| Token { app: app.into(), access, refresh: text(&v["refresh_token"]), until: now + v["expires_in"].as_i64().unwrap_or(0) })
    }
    pub fn write(&self) -> String {
        json!({ "app": self.app, "access": self.access, "refresh": self.refresh, "until": self.until }).to_string()
    }
    pub fn read(s: &str) -> Option<Token> {
        let v: Value = serde_json::from_str(s).ok()?;
        let t = Token { app: text(&v["app"]), access: text(&v["access"]), refresh: text(&v["refresh"]), until: v["until"].as_i64()? };
        (!t.access.is_empty()).then_some(t)
    }
}

/// What came through the pipe is no message.
#[derive(Debug)]
pub struct Nonsense;

/// Cuts the stream of the pipe into messages: a kind and a length, four bytes each, then the text.
#[derive(Default)]
pub struct Frames(Vec<u8>);
impl Frames {
    /// Longer than anything Discord sends.
    const MOST: usize = 4 << 20;
    pub fn push(&mut self, b: &[u8]) {
        self.0.extend_from_slice(b);
    }
    /// `Err` when it makes no sense and the pipe is better closed.
    pub fn take(&mut self) -> Result<Option<(u32, String)>, Nonsense> {
        let Some((head, rest)) = self.0.split_at_checked(8) else { return Ok(None) };
        let n = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        let (kind, len) = (n(&head[..4]), n(&head[4..]) as usize);
        if len > Self::MOST {
            return Err(Nonsense);
        }
        if rest.len() < len {
            return Ok(None);
        }
        let s = String::from_utf8_lossy(&rest[..len]).into_owned();
        self.0.drain(..8 + len);
        Ok(Some((kind, s)))
    }
    pub fn pack(kind: u32, s: &str) -> Vec<u8> {
        [&kind.to_le_bytes()[..], &(s.len() as u32).to_le_bytes(), s.as_bytes()].concat()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state(id: &str, name: &str, muted: bool) -> Value {
        json!({ "nick": name, "user": { "id": id, "username": "u", "avatar": null }, "voice_state": { "self_mute": muted } })
    }
    fn dispatch(evt: &str, data: Value) -> String {
        json!({ "cmd": "DISPATCH", "evt": evt, "data": data }).to_string()
    }
    fn in_call() -> Session {
        let mut s = Session::default();
        let h = s.hear(
            &json!({ "cmd": "GET_SELECTED_VOICE_CHANNEL", "data": { "id": "7", "name": "Lounge", "guild_id": "9", "voice_states": [state("1", "Ann", false), state("2", "Bo", true)] } }).to_string(),
        );
        assert_eq!(h.send.len(), 6, "five things to follow, and the server");
        s
    }
    #[test]
    fn it_knows_who_speaks() {
        let mut s = in_call();
        assert_eq!(s.call.as_ref().unwrap().speakers(), None);
        s.hear(&dispatch("SPEAKING_START", json!({ "user_id": "1" })));
        assert_eq!(s.call.as_ref().unwrap().speakers().as_deref(), Some("Ann"));
        s.hear(&dispatch("SPEAKING_START", json!({ "user_id": "2" })));
        assert_eq!(s.call.as_ref().unwrap().speakers().as_deref(), Some("Ann and Bo"));
        s.hear(&dispatch("SPEAKING_STOP", json!({ "user_id": "1" })));
        assert_eq!(s.call.as_ref().unwrap().speakers().as_deref(), Some("Bo"));
        s.hear(&dispatch("SPEAKING_START", json!({ "user_id": "unknown" })));
        assert_eq!(s.call.as_ref().unwrap().speaking().count(), 1);
    }
    #[test]
    fn people_come_and_go() {
        let mut s = in_call();
        s.hear(&dispatch("VOICE_STATE_CREATE", state("3", "Cy", false)));
        s.hear(&dispatch("SPEAKING_START", json!({ "user_id": "3" })));
        s.hear(&dispatch("VOICE_STATE_UPDATE", state("3", "Cy", true)));
        let c = s.call.as_ref().unwrap();
        assert_eq!((c.people.len(), c.people[2].muted, c.people[2].speaking), (3, true, false));
        s.hear(&dispatch("VOICE_STATE_DELETE", state("1", "Ann", false)));
        assert_eq!(s.call.as_ref().unwrap().people.len(), 2);
    }
    #[test]
    fn leaving_ends_the_call() {
        let mut s = in_call();
        let h = s.hear(&dispatch("VOICE_CHANNEL_SELECT", json!({ "channel_id": null })));
        assert!(s.call.is_none() && h.send.len() == 5 && h.send.iter().all(|m| m.contains("UNSUBSCRIBE")));
        assert!(s.hear(&dispatch("SPEAKING_START", json!({ "user_id": "1" }))).send.is_empty());
    }
    #[test]
    fn looking_again_keeps_who_speaks() {
        let mut s = in_call();
        s.hear(&dispatch("SPEAKING_START", json!({ "user_id": "1" })));
        let h = s.hear(&json!({ "cmd": "GET_SELECTED_VOICE_CHANNEL", "data": { "id": "7", "name": "Lounge", "voice_states": [state("1", "Ann", false)] } }).to_string());
        assert!(h.send.is_empty() && s.call.unwrap().people[0].speaking);
    }
    #[test]
    fn faces_are_only_ever_from_discord() {
        let p = person(&json!({ "user": { "id": "1", "username": "x", "avatar": "../../evil?" } })).unwrap();
        assert_eq!(p.face, "https://cdn.discordapp.com/embed/avatars/0.png");
        assert!(person(&json!({ "user": { "id": "1/2" } })).is_none());
    }
    #[test]
    fn frames_survive_being_cut() {
        let all = [Frames::pack(1, "{\"a\":1}"), Frames::pack(2, "é")].concat();
        let (mut f, mut out) = (Frames::default(), vec![]);
        for b in all {
            f.push(&[b]);
            while let Some(m) = f.take().unwrap() {
                out.push(m);
            }
        }
        assert_eq!(out, [(1, "{\"a\":1}".into()), (2, "é".into())]);
        f.push(&[1, 0, 0, 0, 255, 255, 255, 255]);
        assert!(f.take().is_err());
    }
    #[test]
    fn rubbish_does_nothing() {
        let mut s = in_call();
        for m in ["", "[]", "{}", "{\"cmd\":5}", &dispatch("SPEAKING_START", Value::Null), &dispatch("VOICE_STATE_UPDATE", json!([1]))] {
            assert_eq!(s.hear(m), Heard::default());
        }
        assert_eq!(s.hear(r#"{"cmd":"AUTHENTICATE","evt":"ERROR","data":{"code":4009,"message":"Invalid"}}"#).event, Some(Event::Refused("AUTHENTICATE".into(), "Invalid".into())));
    }
    #[test]
    fn the_question_names_no_address() {
        let m = Session::default().authorize("5", "abc");
        assert!(!m.contains("redirect") && m.contains(r#""response_type":"code""#) && m.contains("S256"));
    }
    #[test]
    fn a_click_sets_one_thing_only() {
        let mut s = Session::default();
        let args = |s: &mut Session, v| serde_json::from_str::<Value>(&s.set(v)).unwrap()["args"].clone();
        let v = s.deaf_next();
        assert_eq!(args(&mut s, v), json!({ "deaf": true }));
        let v = s.mute_next();
        assert_eq!(args(&mut s, v), json!({ "mute": true }));
        s.deaf = true;
        assert_eq!((s.mute_next(), s.deaf_next()), (Voice::Mute(false), Voice::Deaf(false)));
    }
    #[test]
    fn setting_the_voice_is_answered() {
        let mut s = in_call();
        let h = s.hear(r#"{"cmd":"SET_VOICE_SETTINGS","data":{"mute":true,"deaf":false}}"#);
        assert_eq!((h.event, s.mute, s.deaf), (Some(Event::Heeded), true, false));
        assert_eq!(s.hear(&dispatch("VOICE_SETTINGS_UPDATE", json!({ "mute": false }))).event, None);
        assert!(!s.mute);
        let h = s.hear(r#"{"cmd":"SET_VOICE_SETTINGS","evt":"ERROR","data":{"message":"locked"}}"#);
        assert_eq!(h.event, Some(Event::Refused("SET_VOICE_SETTINGS".into(), "locked".into())));
    }
    #[test]
    fn tokens_keep() {
        let t = Token::answer("5", r#"{"access_token":"a","refresh_token":"r","expires_in":100}"#, 1000).unwrap();
        assert_eq!((t.until, Token::read(&t.write())), (1100, Some(t.clone())));
        assert!(Token::answer("5", r#"{"error":"invalid_grant"}"#, 0).is_none());
    }
}
