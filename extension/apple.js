// Runs with the page's own scripts on music.apple.com, because only they can see its player. Tells content.js about the queue.
(() => {
  const kit = () => {
    try {
      return window.MusicKit?.getInstance?.();
    } catch {
      return null;
    }
  };
  document.addEventListener("geminibar-ask", () => {
    const m = kit();
    const at = m?.nowPlayingItemIndex ?? -1;
    const songs = at < 0 ? [] : [...(m.queue?.items ?? [])].slice(at + 1).map((i) => [i.title ?? i.attributes?.name ?? "", i.artistName ?? i.attributes?.artistName ?? ""]);
    document.dispatchEvent(new CustomEvent("geminibar-queue", { detail: JSON.stringify({ songs, playing: !!m?.isPlaying }) }));
  });
  document.addEventListener("geminibar-play", (e) => {
    const m = kit();
    const at = m?.nowPlayingItemIndex ?? -1;
    if (at >= 0 && Number.isInteger(e.detail)) m.changeToMediaAtIndex(at + 1 + e.detail);
  });
})();
