// Executed only by an invisible, short-lived extension document. Exchange the
// three supported settings formats, never a complete profile or session.
(() => {
  const local = chrome.storage.local;
  const send = (type, args) => chrome.runtime.sendMessage({type, ...args});
  const product = chrome.runtime.getManifest().action.default_popup;
  const translate = product === 'popup.html';
  const adblock = product === 'adblock-button-popup.html';
  const allowed = key => translate
    ? ['localConfig', 'fullLocalUserConfig'].includes(key)
    : /^!extdb\.(#config$|@(meta|re|source|st|uid|require|resource)#)/.test(key);
  async function read() {
    if (adblock) {
      const filters = await send('filters.get');
      return filters.filter(f => f.metadata?.origin !== 'experiment')
        .map(f => ({text:f.text, disabled:!!f.disabled, origin:f.metadata?.origin}));
    }
    const all = await local.get(translate ? ['localConfig','fullLocalUserConfig'] : null);
    return Object.fromEntries(Object.entries(all).filter(([key]) => allowed(key)));
  }
  const canonical = v => JSON.stringify(v, (_, value) =>
    value && typeof value === 'object' && !Array.isArray(value)
      ? Object.fromEntries(Object.keys(value).sort().map(k => [k, value[k]])) : value);
  async function write(data) {
    const current = await read();
    if (adblock) {
      const before = new Map(current.map(f => [f.text, f]));
      const after = new Set(data.map(f => f.text));
      for (const rule of data) {
        const old = before.get(rule.text);
        if (!old && (await send('filters.add', rule))?.length) throw Error('invalid rule');
        if ((old?.disabled ?? false) !== rule.disabled) await send('filters.toggle',rule);
      }
      for (const f of current) if (!after.has(f.text)) await send('filters.remove',{text:f.text});
      return false;
    }
    const updates = Object.entries(data).filter(([k,v]) => allowed(k) &&
      canonical(current[k]) !== canonical(v));
    const removed = Object.keys(current).filter(k => !Object.hasOwn(data,k));
    if (updates.length) await local.set(Object.fromEntries(updates));
    if (removed.length) await local.remove(removed);
    return !!(updates.length || removed.length);
  }
  chrome.webview.addEventListener('message', async ({data}) => {
    try {
      const result = data === null ? {snapshot:await read()} : {reload:await write(data)};
      if (product === 'action.html') result.compat = typeof chrome.userScripts === 'undefined';
      chrome.webview.postMessage('mugi:sync:' + JSON.stringify(result));
    } catch {
      chrome.webview.postMessage('mugi:sync:error');
    }
  }, {once:true});
})();
