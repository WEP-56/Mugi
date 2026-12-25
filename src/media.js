// Adapted from OpenArc c62d694b openarc-webview/src/scripts.rs (MIT).
// Only published state crosses into the shell. Commands originate in native UI.
(() => {
  if (window.top !== window || !window.chrome?.webview) return;
  const send = window.chrome.webview.postMessage.bind(window.chrome.webview);
  const items = new Set();
  let last = "", timer, selected;
  function update() {
    clearTimeout(timer);
    for (const m of items) {
      if (m.ended || !m.currentSrc && !m.srcObject || m.paused && !m.isConnected) items.delete(m);
    }
    selected = [...items].reverse().find(m => !m.paused) || [...items].pop();
    const m = selected, meta = navigator.mediaSession?.metadata;
    const state = JSON.stringify({mugiMedia: true, present: !!m, paused: !!m?.paused,
      position: Math.floor(m?.currentTime || 0), duration: Number.isFinite(m?.duration) ? Math.floor(m.duration) : 0,
      title: String(meta?.title || "").slice(0,160), artist: String(meta?.artist || "").slice(0,100),
      volume: m?.volume ?? 1, rate: m?.playbackRate ?? 1,
      video: m instanceof HTMLVideoElement});
    if (state !== last) { last = state; send(state); }
    if (m && !m.paused) timer = setTimeout(update, 1000);
  }
  update();
  function track(e) {
    const m = e.target;
    if (!(m instanceof HTMLMediaElement)) return;
    if (e.type === "playing" || e.type === "play") {
      items.delete(m); items.add(m);
    }
    if (items.has(m)) queueMicrotask(update);
  }
  for (const event of ["play","playing","pause","ended","emptied","seeked","volumechange","ratechange"]) addEventListener(event,track,true);
  Object.defineProperty(window,"__mugiPlayback", {value: (action, value) => {
    const m=selected;
    if (!m) return;
    if (action === "seek" && Number.isFinite(m.duration)) m.currentTime = value * m.duration;
    if (action === "volume") m.volume = value;
    if (action === "rate") {
      const rates = [0.5,0.75,1,1.25,1.5,1.75,2];
      m.playbackRate = rates.find(rate => rate > m.playbackRate) || rates[0];
    }
    if (action === "toggle") m.paused ? m.play().catch(update) : m.pause();
    if ((action === "back" || action === "ahead") && Number.isFinite(m.duration))
      m.currentTime=Math.max(0,Math.min(m.duration,m.currentTime+(action==="back"?-10:10)));
    queueMicrotask(update);
  }});
})();
