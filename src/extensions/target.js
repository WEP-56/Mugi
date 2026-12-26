// Listen only in the top frame. This event cannot dispatch commands.
// The browser supplies the tab identity to the receiving worker.
addEventListener("mugi-target-" + chrome.runtime.id, event => {
  if (typeof event.detail === "string" && /^[a-f0-9]{32}$/.test(event.detail)) {
    chrome.runtime.sendMessage({mugiTarget: event.detail}).catch(() => {});
  }
});
