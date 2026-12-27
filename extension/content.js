// Reads what comes next from the page, and clicks there when a song is clicked in GeminiBar. Looks every two seconds, and only
// while there is something to play; sends only what has changed.
(() => {
  const text = (e, q) => (q ? e?.querySelector(q) : e)?.textContent.trim().replace(/\s+/g, " ") ?? "";
  const seen = (e) => e && !e.closest("[hidden]");
  const click = (e) => e?.click();

  // Everything after the one that is chosen. Without a chosen one the list belongs to something else.
  const after = (rows, song) => {
    const at = rows.findIndex((r) => r.hasAttribute("selected"));
    return at < 0 ? [] : rows.slice(at + 1).map(song);
  };

  const youtube = () => {
    if (location.pathname !== "/watch") return { songs: [] };
    const list = [...document.querySelectorAll("ytd-playlist-panel-renderer")].find((p) => seen(p) && p.querySelector("ytd-playlist-panel-video-renderer[selected]"));
    if (list) {
      const songs = after([...list.querySelectorAll("ytd-playlist-panel-video-renderer")], (r) => ({ title: text(r, "#video-title"), by: text(r, "#byline"), go: () => click(r.querySelector("a#wc-endpoint")) }));
      return { songs };
    }
    // A single video: what the button for the next one says, then the suggestions beside it.
    const next = document.querySelector(".ytp-next-button");
    const id = (u) => new URL(u, location.href).searchParams.get("v");
    const title = next?.dataset.tooltipText;
    const first = title && next.href !== "" && next.getAttribute("href") ? { title, by: "", id: id(next.getAttribute("href")), go: () => click(next) } : null;
    const others = [...document.querySelectorAll("ytd-watch-next-secondary-results-renderer yt-lockup-view-model")].flatMap((e) => {
      const a = e.querySelector("h3 a");
      // Whole playlists are suggested too; those are no songs.
      const single = e.querySelector("[class*=content-id-]")?.className.match(/content-id-([\w-]{11})(\s|$)/);
      return a && single && seen(e) ? [{ title: text(a), by: text(e, "[class*=MetadataRow]"), id: single[1], go: () => click(a) }] : [];
    });
    if (first) first.by = others.find((o) => o.id === first.id)?.by ?? "";
    return { songs: first ? [first, ...others.filter((o) => o.id !== first.id)] : others, guess: true };
  };

  const music = () => {
    const rows = [...document.querySelectorAll("ytmusic-player-queue ytmusic-player-queue-item")].filter(seen);
    return { songs: after(rows, (r) => ({ title: text(r, ".song-title"), by: text(r, ".byline"), go: () => click(r.querySelector("ytmusic-play-button-renderer")) })) };
  };

  let told = null;
  const apple = () => {
    told = null;
    // Answered before this returns.
    document.dispatchEvent(new CustomEvent("geminibar-ask"));
    const songs = Array.isArray(told?.songs) ? told.songs : [];
    return { playing: told?.playing, songs: songs.map(([title, by], i) => ({ title: String(title), by: String(by), go: () => document.dispatchEvent(new CustomEvent("geminibar-play", { detail: i })) })) };
  };
  if (location.hostname === "music.apple.com") {
    document.addEventListener("geminibar-queue", (e) => {
      try {
        told = JSON.parse(e.detail);
      } catch {
        told = null;
      }
    });
  }

  const read = { "www.youtube.com": youtube, "music.youtube.com": music, "music.apple.com": apple }[location.hostname];
  if (!read) return;
  let port = null;
  let last = "";
  let at = 0;
  let quiet = 0;

  function look() {
    const now = navigator.mediaSession?.metadata?.title;
    if (!now) return port && (port.disconnect(), (port = null), (last = ""));
    const q = read();
    const playing = q.playing ?? [...document.querySelectorAll("video, audio")].some((m) => !m.paused && !m.ended);
    const message = { now, playing, guess: !!q.guess, songs: q.songs.map((s) => [s.title, s.by]) };
    const said = JSON.stringify(message);
    // Now and then again, in case GeminiBar was not there the last time.
    if (said === last && Date.now() - at < 30000) return;
    if (!port) {
      if (Date.now() < quiet) return;
      port = chrome.runtime.connect({ name: "queue" });
      port.onMessage.addListener(play);
      port.onDisconnect.addListener(() => {
        void chrome.runtime.lastError;
        [port, last, quiet] = [null, "", Date.now() + 20000];
      });
    }
    [last, at] = [said, Date.now()];
    port.postMessage(message);
  }
  function play(m) {
    if (!Number.isInteger(m?.play)) return;
    const { songs } = read();
    // The list may have moved on since it was shown.
    const s = songs[m.play]?.title === m.title ? songs[m.play] : songs.find((s) => s.title === m.title);
    s?.go();
  }
  const timer = setInterval(() => {
    // After an update of the extension this copy of the script is on its own.
    if (!chrome.runtime?.id) return clearInterval(timer);
    look();
  }, 2000);
})();
