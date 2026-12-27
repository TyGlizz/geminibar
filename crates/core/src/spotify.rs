//! What Spotify says will play next. Only the words; asking is in the platform.
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Song {
    pub title: String,
    /// The artists, or the show of an episode.
    pub by: String,
    /// Address of the picture; empty without one.
    pub cover: String,
}

/// The songs after the current one, in order.
pub fn queue(body: &str) -> Option<Vec<Song>> {
    let v: Value = serde_json::from_str(body).ok()?;
    let songs: Vec<Song> = v["queue"].as_array()?.iter().filter_map(song).collect();
    // With one song on repeat, or nothing left, Spotify fills the list with the same one over and over.
    let same = songs.len() > 1 && songs.iter().all(|s| *s == songs[0]);
    Some(if same { songs.into_iter().take(1).collect() } else { songs })
}

/// What it plays now, by name.
pub fn now(body: &str) -> String {
    let v: Value = serde_json::from_str(body).unwrap_or_default();
    v["currently_playing"]["name"].as_str().unwrap_or_default().into()
}

fn song(v: &Value) -> Option<Song> {
    let title = v["name"].as_str().filter(|t| !t.is_empty())?.to_string();
    let episode = v["type"] == "episode";
    let by = if episode {
        v["show"]["name"].as_str().unwrap_or_default().to_string()
    } else {
        v["artists"].as_array().into_iter().flatten().filter_map(|a| a["name"].as_str()).collect::<Vec<_>>().join(", ")
    };
    // The smallest that is still sharp in a row of the list.
    let all = if episode { &v["images"] } else { &v["album"]["images"] };
    let wide = |i: &&Value| i["width"].as_u64().unwrap_or(0);
    let all: Vec<&Value> = all.as_array().into_iter().flatten().collect();
    let best = all.iter().copied().filter(|i| wide(i) >= 64).min_by_key(wide).or(all.first().copied());
    let cover = best.and_then(|i| i["url"].as_str()).unwrap_or_default().to_string();
    Some(Song { title, by, cover })
}

/// What the browser brings back after the question: the code, if the answer belongs to `state`.
pub fn answer(request: &str, state: &str) -> Option<Result<String, String>> {
    let path = request.lines().next()?.strip_prefix("GET ")?.split(' ').next()?;
    let (page, query) = path.split_once('?')?;
    let get = |k: &str| query.split('&').find_map(|p| p.strip_prefix(k)?.strip_prefix('='));
    if page != "/callback" || state.is_empty() || get("state") != Some(state) {
        return None;
    }
    // Codes are made of characters that need no escaping. Anything else is not one.
    let plain = |s: &&str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.~".contains(&b));
    match get("code").filter(plain) {
        Some(c) => Some(Ok(c.to_string())),
        None => Some(Err(get("error").filter(plain).unwrap_or("no answer").to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn track(name: &str) -> Value {
        json!({ "type": "track", "name": name, "artists": [{ "name": "A" }, { "name": "B" }], "album": { "images": [
            { "url": "https://i.scdn.co/image/big", "width": 640 }, { "url": "https://i.scdn.co/image/mid", "width": 300 }, { "url": "https://i.scdn.co/image/small", "width": 64 }] } })
    }
    #[test]
    fn songs_and_episodes_are_read() {
        let e = json!({ "type": "episode", "name": "Two", "show": { "name": "Talk" }, "images": [] });
        let q = queue(&json!({ "currently_playing": null, "queue": [track("One"), e, { "type": "track" }] }).to_string()).unwrap();
        assert_eq!(q, [Song { title: "One".into(), by: "A, B".into(), cover: "https://i.scdn.co/image/small".into() }, Song { title: "Two".into(), by: "Talk".into(), cover: String::new() }]);
    }
    #[test]
    fn one_song_over_and_over_is_one() {
        assert_eq!(queue(&json!({ "queue": [track("One"), track("One"), track("One")] }).to_string()).unwrap().len(), 1);
        assert_eq!(queue(&json!({ "queue": [track("One"), track("One"), track("Two")] }).to_string()).unwrap().len(), 3);
        assert_eq!(queue(r#"{"queue":[]}"#), Some(vec![]));
        assert_eq!(queue("{}"), None);
        assert_eq!(queue("<html>"), None);
        assert_eq!([now(&json!({ "currently_playing": track("One") }).to_string()), now("{}"), now("<html>")], ["One", "", ""]);
    }
    #[test]
    fn only_our_own_answer_counts() {
        let r = |q: &str| answer(&format!("GET /callback?{q} HTTP/1.1\r\nHost: x\r\n\r\n"), "s1");
        assert_eq!(r("code=abc-1&state=s1"), Some(Ok("abc-1".into())));
        assert_eq!(r("error=access_denied&state=s1"), Some(Err("access_denied".into())));
        assert_eq!(r("code=abc&state=other"), None);
        assert_eq!(r("code=abc"), None);
        assert_eq!(r("code=a%26b&state=s1"), Some(Err("no answer".into())));
        assert_eq!(answer("GET /favicon.ico HTTP/1.1", "s1"), None);
        assert_eq!(answer("GET /callback?code=a&state= HTTP/1.1", ""), None);
        assert_eq!(answer("", "s1"), None);
    }
}
