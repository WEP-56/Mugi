// Visual hint only. Keep native drag data and the page's drop handlers untouched.
(() => {
  if (window.top !== window || !window.chrome?.webview) return;
  const send = window.chrome.webview.postMessage.bind(window.chrome.webview);
  let showing = false;
  function hint(on) {
    if (showing === on) return;
    showing = on;
    send(on ? "mugi:drag:link" : "mugi:drag:end");
  }
  function enter(e) {
    if (!e.isTrusted || !e.dataTransfer) return;
    const data = e.dataTransfer;
    if (e.type === "dragstart") {
      const url = data.getData("text/uri-list") || data.getData("text/plain");
      if (url) return hint(/^https?:\/\//i.test(url.trim()));
    }
    hint(data.types.includes("text/uri-list") && !data.types.includes("Files"));
  }
  addEventListener("dragstart", enter, true);
  addEventListener("dragenter", enter, true);
  addEventListener("dragleave", e => {
    const outside = e.clientX <= 0 || e.clientY <= 0 ||
                    e.clientX >= innerWidth - 1 || e.clientY >= innerHeight - 1;
    if (!e.relatedTarget && outside) hint(false);
  }, true);
  for (const event of ["drop", "dragend", "pagehide"]) addEventListener(event, () => hint(false), true);
})();
