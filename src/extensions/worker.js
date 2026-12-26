(() => {
  const pending = new Map();
  const commands = new Set();
  const event = chrome.commands?.onCommand;
  if (event) {
    const add = event.addListener.bind(event), remove = event.removeListener.bind(event);
    event.addListener = fn => { commands.add(fn); add(fn); };
    event.removeListener = fn => { commands.delete(fn); remove(fn); };
  }
  chrome.runtime.onMessage.addListener((msg, sender) => {
    if (sender.id !== chrome.runtime.id || !sender.tab || sender.frameId !== 0 ||
        !/^https?:/.test(sender.url) || !/^[a-f0-9]{32}$/.test(msg?.mugiTarget)) return;
    if (pending.size >= 16) pending.delete(pending.keys().next().value);
    pending.set(msg.mugiTarget, {tab:sender.tab, time:Date.now()});
  });
  let selected;
  const query = chrome.tabs.query.bind(chrome.tabs);
  chrome.tabs.query = (opts, cb) => {
    if (!selected || !opts?.active) return cb ? query(opts,cb) : query(opts);
    const result = Promise.resolve([selected.tab]);
    if (cb) result.then(cb); else return result;
  };
  chrome.runtime.onConnect.addListener(port => {
    if (port.sender?.id !== chrome.runtime.id || !port.sender.url) return;
    const page = port.sender.url.split(/[?#]/)[0];
    const popup = chrome.runtime.getManifest().action.default_popup;
    if (port.name === "mugi-popup" && page === chrome.runtime.getURL(popup)) {
      port.onMessage.addListener(token => {
        const match = pending.get(token);
        if (!match || (match.popupId !== undefined
          ? match.popupId !== port.sender.tab?.id : Date.now() - match.time > 8000)) return;
        // A toggle inside the popup reloads its document. Preserve the binding
        // for that popup WebView only, until a new action replaces it.
        match.popupId = port.sender.tab?.id;
        match.time = Date.now();
        selected = {port, tab:{...match.tab, active:true, highlighted:true}};
      });
      port.onDisconnect.addListener(() => { if (selected?.port === port) selected = null; });
      return;
    }
    if (port.name !== "mugi-action" || page !== chrome.runtime.getURL("mugi-action.html")) return;
    port.onDisconnect.addListener(() => { if (selected?.port === port) selected = null; });
    port.onMessage.addListener(async ({token, command}) => {
      const match = pending.get(token);
      if (!match || Date.now() - match.time > 8000) return port.postMessage(null);
      if (command) pending.delete(token);
      const tab = {...match.tab, active:true, highlighted:true};
      selected = {port,tab};
      if (command) {
        if (!Object.hasOwn(chrome.runtime.getManifest().commands || {}, command) || !commands.size)
          return port.postMessage({error:"扩展没有注册该命令"});
        // An async listener can query the active tab after reading its settings.
        // Keep the action port and its tab binding alive through that query.
        try {
          await Promise.all(Array.from(commands, fn => fn(command, tab)));
        } catch {
          if (selected?.port === port) port.postMessage({error:"扩展命令执行失败"});
          return;
        }
        if (selected?.port !== port) return;
      }
      port.postMessage(tab);
    });
  });
})();
