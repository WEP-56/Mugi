// Keep only a document-local flag. Never send form or file values to Mugi.
(() => {
  let edited = false;
  for (const event of ['input', 'change', 'drop', 'paste']) {
    addEventListener(event, e => {
      if (e.isTrusted && (e.type !== 'input' || e.target?.type !== 'range')) edited = true;
    }, true);
  }
  Object.defineProperty(window, '__mugiCanSuspend', {value: () => {
    if (edited || document.readyState !== 'complete' || document.pictureInPictureElement) return false;
    for (const input of document.querySelectorAll('input[type=file]')) if (input.files.length) return false;
    for (const m of document.querySelectorAll('audio,video')) {
      if (!m.paused || m.srcObject?.active) return false;
    }
    for (const frame of document.querySelectorAll('iframe,frame')) {
      try {
        if (frame.contentWindow?.__mugiCanSuspend?.() === false) return false;
      } catch {
        if (/camera|microphone|display-capture/.test(frame.allow || '')) return false;
      }
    }
    return true;
  }});
})();
