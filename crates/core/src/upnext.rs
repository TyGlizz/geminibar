//! What a page in the browser plays next, as our extension tells it. It comes from web pages, so nothing in it is believed:
//! it is text to show, never an address, a path or a command.
use crate::spotify::Song;
use serde_json::{json, Value};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Queue {
    /// What the page plays, by the name it also tells Windows.
    pub now: String,
    pub songs: Vec<Song>,
    /// Only the first one is sure; the others are what the page suggests.
    pub guess: bool,
}

/// Longer than any title, and more songs than anybody scrolls through. A page that says more is up to something.
const LONG: usize = 300;
const MOST: usize = 5000;

fn plain(v: &Value) -> String {
    let s: String = v.as_str().unwrap_or_default().chars().filter(|c| !c.is_control() && !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')).take(LONG).collect();
    s.trim().into()
}
pub fn read(message: &str) -> Option<Queue> {
    let v: Value = serde_json::from_str(message).ok()?;
    let song = |s: &Value| Song { title: plain(&s[0]), by: plain(&s[1]), cover: String::new() };
    // One without a title keeps its place: a click goes by the number.
    let songs = v["songs"].as_array()?.iter().take(MOST).map(song).collect();
    Some(Queue { now: plain(&v["now"]), songs, guess: v["guess"] == true })
}
/// What a click asks the page for. The title goes along, in case the list has changed in the meantime.
pub fn play(i: usize, title: &str) -> String {
    json!({ "play": i, "title": title }).to_string()
}

/// Whether this belongs to the song Windows names. Another tab may be the one that plays.
pub fn same(a: &str, b: &str) -> bool {
    let bare = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let (a, b) = (bare(a), bare(b));
    !a.is_empty() && !b.is_empty() && (a == b || a.len().min(b.len()) >= 8 && (a.starts_with(&b) || b.starts_with(&a)))
}
/// Whether the app Windows names is a browser our extension can live in.
pub fn browser(app: &str) -> bool {
    let a = app.to_lowercase();
    ["chrome", "msedge", "microsoftedge", "brave", "vivaldi", "chromium"].iter().any(|b| a.contains(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_queue_is_read() {
        let q = read(r#"{"now":"One","guess":true,"songs":[["Two","B"],["",""],["Four",null]]}"#).unwrap();
        assert_eq!((q.now.as_str(), q.guess, q.songs.len()), ("One", true, 3));
        assert_eq!((q.songs[0].title.as_str(), q.songs[0].by.as_str(), q.songs[2].by.as_str()), ("Two", "B", ""));
        assert_eq!(read(r#"{"now":"One","songs":[]}"#), Some(Queue { now: "One".into(), ..Default::default() }));
    }
    #[test]
    fn a_page_cannot_do_more_than_name_songs() {
        for m in ["", "[]", "{}", r#"{"songs":5}"#, r#"{"songs":{"a":1}}"#] {
            assert_eq!(read(m), None, "{m}");
        }
        let q = read(&json!({ "now": 5, "cover": "https://x.y", "songs": [["a\u{202e}b\nc\u{0}", "x".repeat(9999), "https://x.y/z.png"], "no", 7] }).to_string()).unwrap();
        assert_eq!((q.songs[0].title.as_str(), q.songs[0].by.len(), q.songs.len()), ("abc", LONG, 3));
        assert!(q.songs.iter().all(|s| s.cover.is_empty()), "nothing to fetch comes from there");
        let many = json!({ "songs": vec![["a", "b"]; MOST + 9] }).to_string();
        assert_eq!(read(&many).unwrap().songs.len(), MOST);
    }
    #[test]
    fn the_right_tab() {
        assert!(same("Take On Me", "take on me"));
        assert!(same("Never Gonna Give You Up (Official Video)", "Never Gonna Give You Up"));
        assert!(!same("Take On Me", "Africa") && !same("", "") && !same("Hello", "Hell"));
        assert!(browser("Brave") && browser("MSEdge") && browser("Chrome.UserData.Default") && !browser("Spotify.exe") && !browser("308046B0AF4A39CB"));
    }
    #[test]
    fn a_click_names_the_song() {
        assert_eq!(play(3, "a \"b\""), r#"{"play":3,"title":"a \"b\""}"#);
    }
}
