(() => {
  const tab = JSON.parse(sessionStorage.getItem("mugi.tab") || "null");
  if (!tab) return;
  const port = chrome.runtime.connect({name:"mugi-popup"});
  port.postMessage(sessionStorage.getItem("mugi.token"));
  addEventListener("pagehide", () => port.disconnect(), {once:true});
  addEventListener("DOMContentLoaded", () => {
    let lastHeight = 0;
    new ResizeObserver(() => {
      const box = document.body.getBoundingClientRect();
      const height = Math.ceil(box.bottom + parseFloat(getComputedStyle(document.body).marginBottom));
      if (height && height !== lastHeight) {
        lastHeight = height;
        chrome.webview?.postMessage("mugi:popup-height:" + height);
      }
    }).observe(document.body);
  }, {once:true});
  if (location.pathname === '/action.html') {
    // Its global switch restarts the background and loses the active tab.
    // Close after the storage commit. Reopening resolves a fresh tab binding.
    chrome.storage.onChanged.addListener((changes, area) => {
      const change = changes['!extdb.#config'];
      if (area === 'local' && change &&
          change.oldValue?.value?.enabled !== change.newValue?.value?.enabled) {
        chrome.webview?.postMessage('mugi:extension-change');
        setTimeout(() => window.close(), 0);
      }
    });
    // WebView2 has no browser window to handle tabs.create from these menu items.
    addEventListener('click', event => {
      const row = event.target.closest('tr');
      if (!row) return;
      const route = row.querySelector('i.fa-plus-square') ? 'new-user-script+editor'
        : row.querySelector('i.fa-cog') ? 'dashboard' : null;
      if (!route) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      location.href = chrome.runtime.getURL('options.html#nav=' + route);
    }, true);
  }
  const query = chrome.tabs.query.bind(chrome.tabs);
  chrome.tabs.query = (opts, cb) => {
    if (!(opts?.active || opts?.currentWindow || opts?.lastFocusedWindow))
      return cb ? query(opts,cb) : query(opts);
    const result = Promise.resolve(opts.active === false ? [] : [tab]);
    if (cb) result.then(cb); else return result;
  };
  chrome.runtime.openOptionsPage = cb => {
    location.href = chrome.runtime.getURL("options.html");
    if (cb) cb(); else return Promise.resolve();
  };
})();
