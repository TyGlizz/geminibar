//! What to tell when something goes wrong. The user sees it before anybody else does, and sends it or not.

/// The end of a long story says little: the first lines name the place.
const LONG: usize = 4000;

/// `crash`: what the program wrote down when it last failed. `home` is the user's folder, whose name is nobody's business.
pub fn text(version: &str, windows: &str, screens: &str, crash: Option<&str>, home: &str) -> String {
    let mut out = format!("GeminiBar {version}\nWindows {windows}\nScreens: {screens}\n");
    if let Some(c) = crash.map(str::trim).filter(|c| !c.is_empty()) {
        out += "\nLast crash:\n```\n";
        out.extend(hide(c, home).chars().take(LONG));
        out += "\n```\n";
    }
    out + "\nWhat happened, and what did you expect?\n"
}
fn hide(s: &str, home: &str) -> String {
    let name = home.rsplit('\\').next().unwrap_or("");
    // Short names are part of too many words. The folder in front of them is not.
    let mut out = s.to_string();
    for (what, with) in [(home.to_string(), "%USERPROFILE%"), (home.replace('\\', "/"), "%USERPROFILE%"), (if name.len() > 2 { name.to_string() } else { String::new() }, "<user>")] {
        if what.is_empty() {
            continue;
        }
        let low = what.to_ascii_lowercase();
        // Go on behind what was put in: somebody may be called "user".
        let mut from = 0;
        while let Some(i) = out[from..].to_ascii_lowercase().find(&low) {
            out.replace_range(from + i..from + i + low.len(), with);
            from += i + with.len();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_does_not_name_the_user() {
        let crash = "panicked at C:\\Users\\Ada\\x.rs\nc:/users/ada/y.rs by ADA";
        let t = text("1.2.3", "26300.1", "1920 x 1080 at 100%", Some(crash), r"C:\Users\Ada");
        assert!(!t.to_lowercase().contains("ada") && t.contains("%USERPROFILE%\\x.rs"), "{t}");
        assert!(t.starts_with("GeminiBar 1.2.3\nWindows 26300.1\nScreens: 1920 x 1080 at 100%\n"));
    }
    #[test]
    fn a_user_called_user_does_not_keep_it_busy() {
        assert_eq!(hide("by user, \u{e9}User", r"C:\Users\user"), "by <user>, \u{e9}<user>");
    }
    #[test]
    fn without_a_crash_it_says_nothing_of_one() {
        assert!(!text("1", "2", "3", None, "").contains("crash") && !text("1", "2", "3", Some(" "), "").contains("crash"));
        assert!(text("1", "2", "3", Some(&"é".repeat(9000)), "").chars().count() < LONG + 200);
    }
}
