"use strict";
const SEC_KEY = "mapview.sec.";
S.ltab = "map";
function secLoad() {
  for (const d of document.querySelectorAll("#side details.sec")) {
    let v = null;
    try { v = localStorage.getItem(SEC_KEY + d.id); } catch {}
    if (v !== null) d.open = v === "1";
    d.addEventListener("toggle", () => { try { localStorage.setItem(SEC_KEY + d.id, d.open ? "1" : "0"); } catch {} });
  }
}
function ltabShow(name) {
  S.ltab = name === "settings" ? "settings" : "map";
  $("pane-map").style.display = S.ltab === "map" ? "" : "none";
  $("pane-settings").style.display = S.ltab === "settings" ? "" : "none";
  $("ltab-map").className = S.ltab === "map" ? "on" : "";
  $("ltab-settings").className = S.ltab === "settings" ? "on" : "";
}
function ltabPick(name) { ltabShow(name); history.replaceState(null, "", hashText()); }
function helpShow(on) { const h = $("help"); h.style.display = on ? "block" : "none"; $("helpbtn").className = on ? "on" : ""; if (on) h.style.top = ($("bar").offsetTop + $("bar").offsetHeight + 6) + "px"; }
$("ltab-map").addEventListener("click", () => ltabPick("map"));
$("ltab-settings").addEventListener("click", () => ltabPick("settings"));
$("helpbtn").addEventListener("click", e => { e.stopPropagation(); helpShow($("help").style.display !== "block"); });
document.addEventListener("click", e => { if (!$("help").contains(e.target)) helpShow(false); });
window.addEventListener("keydown", e => { if (e.key === "Escape") helpShow(false); });
secLoad();
