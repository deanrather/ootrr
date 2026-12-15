(function () {
  const NO_PORT = "The Score Manager needs DevTools in a browser. Start it without --stdio.";
  let shown = null;

  function say(panel, text) {
    const p = document.createElement("p");
    p.textContent = text;
    panel.replaceChildren(p);
  }

  async function open() {
    const panel = document.getElementById("panel-scores");
    if (!panel || shown) return;
    shown = document.createElement("iframe");
    shown.title = "Score Manager";
    try {
      const res = await fetch("/api/info");
      const info = await res.json();
      if (!info.score_port) {
        shown = null;
        say(panel, NO_PORT);
        return;
      }
      shown.src = "http://" + location.hostname + ":" + info.score_port + "/";
      panel.replaceChildren(shown);
    } catch (e) {
      shown = null;
      say(panel, "The Score Manager did not load. " + (e.message || e));
    }
  }

  function reload() {
    if (!shown) return Promise.resolve();
    shown = null;
    return open();
  }

  window.ScoreFrame = { open, reload };
})();
