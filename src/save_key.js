// WebView2 passes Ctrl+S to the page without a default Save As action.
// Let editors cancel it synchronously, including in a capture listener.
(() => {
  if (!window.chrome?.webview) return;
  const send = window.chrome.webview.postMessage.bind(window.chrome.webview);
  addEventListener("keydown", e => {
    if (e.isTrusted && e.ctrlKey && !e.shiftKey && !e.altKey && !e.repeat && e.keyCode === 83) {
      setTimeout(() => { if (!e.defaultPrevented) send("mugi:save"); }, 0);
    }
  }, true);
})();
