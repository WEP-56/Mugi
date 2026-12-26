(async () => {
  const [token, command] = location.hash.slice(1).split("/");
  const port = chrome.runtime.connect({name:"mugi-action"});
  const fail = message => { document.body.textContent = message; };
  let attempts = 0;
  const timer = setTimeout(() => fail("无法连接扩展，请刷新网页后重试。"), 5000);
  port.onDisconnect.addListener(() => fail("扩展后台连接已断开，请刷新网页后重试。"));
  port.onMessage.addListener(tab => {
    if (!tab && ++attempts > 40) return fail("请刷新网页后重试。");
    if (!tab) return setTimeout(() => port.postMessage({token,command}), 100);
    clearTimeout(timer);
    if (tab.error) return fail(tab.error);
    if (command) return window.close();
    sessionStorage.setItem("mugi.tab", JSON.stringify(tab));
    sessionStorage.setItem("mugi.token", token);
    const popup = chrome.runtime.getManifest().action.default_popup;
    const url = new URL(chrome.runtime.getURL(popup));
    if (popup === "adblock-button-popup.html") url.searchParams.set("tabId",tab.id);
    if (popup === "action.html") url.hash = String(tab.id);
    location.replace(url);
  });
  port.postMessage({token,command});
})();
