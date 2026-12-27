// Passes the queue of the tab that plays on to GeminiBar, and clicks back. Only talks to our own content script and to
// the program on this PC; there is no address of any server in here.
const HOST = "io.github.tyglizz.geminibar";
const tabs = new Map();
let native = null;
let shown = null;
let last = "";
let failed = 0;

chrome.runtime.onConnect.addListener((port) => {
  if (port.name !== "queue" || port.sender?.id !== chrome.runtime.id) return port.disconnect();
  port.onMessage.addListener((m) => {
    tabs.set(port, { ...m, at: m.playing ? Date.now() : (tabs.get(port)?.at ?? 0) });
    tell();
  });
  port.onDisconnect.addListener(() => {
    tabs.delete(port);
    tell();
  });
});

function tell() {
  // The tab that plays, or else the one that played last.
  shown = [...tabs.keys()].sort((a, b) => tabs.get(b).playing - tabs.get(a).playing || tabs.get(b).at - tabs.get(a).at)[0] ?? null;
  if (!shown) {
    // Without music nothing of ours needs to run.
    native?.disconnect();
    native = null;
    last = "";
    return;
  }
  if (!native) {
    if (Date.now() - failed < 20000) return;
    native = chrome.runtime.connectNative(HOST);
    native.onMessage.addListener((m) => shown?.postMessage(m));
    native.onDisconnect.addListener(() => {
      // GeminiBar is not running, or does not want this. The page asks again in a while.
      void chrome.runtime.lastError;
      native = null;
      last = "";
      failed = Date.now();
    });
  }
  const { now, songs, guess } = tabs.get(shown);
  const text = JSON.stringify({ now, songs, guess });
  if (text !== last) {
    last = text;
    native.postMessage({ now, songs, guess });
  }
}
