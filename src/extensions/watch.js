// A change notification contains no storage data. The native side reads the
// latest state from its own extension document after writes have settled.
(() => {
  if (globalThis.mugiWatching || !chrome.runtime?.id || !chrome.webview) return;
  globalThis.mugiWatching = true;
  const notify = () => chrome.webview.postMessage('mugi:extension-change');
  const popup = chrome.runtime.getManifest().action.default_popup;
  if (popup === 'adblock-button-popup.html') {
    const port = chrome.runtime.connect({name:'ui'});
    port.onMessage.addListener(msg => { if (msg?.type === 'filters.respond') notify(); });
    port.postMessage({type:'filters.listen',filter:['added','removed','changed']});
    // The popup can close itself before the worker finishes a site exception.
    if (location.pathname === '/' + popup) addEventListener('click',notify,true);
    return;
  }
  chrome.storage.onChanged.addListener((changes, area) => {
    if (area === 'local' && Object.keys(changes).some(k =>
      popup === 'popup.html' ? ['localConfig','fullLocalUserConfig'].includes(k)
      : k.startsWith('!extdb.@') || k === '!extdb.#config')) notify();
  });
})();
