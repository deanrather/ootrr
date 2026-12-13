import { $, h, fill } from "./dom.js";
import { score_tip_badges } from "./scores.js";
import { badge_info } from "./rules.js";

let owner = null;
let make = null;
let held = false;

function box() {
  return $("#tip");
}

function place(btn) {
  const t = box();
  t.style.left = "0px";
  const r = btn.getBoundingClientRect();
  const x = Math.min(Math.max(8, r.left - 12), window.innerWidth - t.offsetWidth - 8);
  let y = r.bottom + 8;
  if (y + t.offsetHeight > window.innerHeight - 8) y = Math.max(8, r.top - t.offsetHeight - 8);
  t.style.left = `${x}px`;
  t.style.top = `${y}px`;
}

function undescribe() {
  for (const el of document.querySelectorAll('[aria-describedby="tip"]')) el.removeAttribute("aria-describedby");
}

export function hide() {
  const t = box();
  if (t) t.hidden = true;
  undescribe();
  owner = null;
  make = null;
  held = false;
}

export function show(btn, content, hold) {
  const t = box();
  if (!t) return;
  undescribe();
  fill(t, content());
  t.classList.toggle("held", Boolean(hold));
  t.hidden = false;
  owner = btn;
  make = content;
  held = Boolean(hold);
  const control = btn.querySelector("input");
  if (control) control.setAttribute("aria-describedby", "tip");
  place(btn);
}

export function leave(btn) {
  if (owner === btn && !held) hide();
}

export function redraw(btn) {
  if (owner !== btn) return;
  fill(box(), make());
  place(btn);
}

function with_badge(content, badge) {
  if (!badge) return content;
  return () => {
    const strip = score_tip_badges(badge);
    const body = content();
    if (!strip) return body;
    return Array.isArray(body) ? [strip, ...body] : [strip, body];
  };
}

function wire(b, make_tip) {
  b.addEventListener("mouseenter", () => show(b, make_tip));
  b.addEventListener("mouseleave", () => leave(b));
  b.addEventListener("focus", () => show(b, make_tip));
  b.addEventListener("blur", () => leave(b));
  b.addEventListener("click", () => (owner === b ? hide() : show(b, make_tip)));
  return b;
}

export function tip_button(label, content, badge) {
  const make_tip = with_badge(content, badge);
  return wire(h("button", { type: "button", class: "qb", "aria-label": `About ${label}` }, "?"), make_tip);
}

const NS = "http://www.w3.org/2000/svg";
const ICONS = {
  star: "M8 1.6l1.95 4.05 4.45.55-3.27 3.05.85 4.4L8 11.5l-3.98 2.15.85-4.4L1.6 6.2l4.45-.55z",
  up: "M8 13.5V3M3.5 7.5 8 3l4.5 4.5",
  warn: "M8 1.8 14.8 13.8H1.2zM8 6.2v3.6M8 11.6v.2",
};

export function status_icon(name) {
  const svg = document.createElementNS(NS, "svg");
  const filled = name === "star";
  const look = { viewBox: "0 0 16 16", "aria-hidden": "true", fill: filled ? "currentColor" : "none", stroke: "currentColor", "stroke-width": filled ? "1" : "1.7", "stroke-linecap": "round", "stroke-linejoin": "round" };
  for (const [k, v] of Object.entries(look)) svg.setAttribute(k, v);
  const p = document.createElementNS(NS, "path");
  p.setAttribute("d", ICONS[name] || ICONS.warn);
  svg.append(p);
  return svg;
}

export function stamp_text(stability) {
  const st = stability || {};
  const lines = [];
  if (st.created) lines.push(`Added in ${st.created}.`);
  if (st.updated && st.updated !== st.created) lines.push(`Changed in ${st.updated}.`);
  if (!st.certified) lines.push("Not tested in the game yet.");
  else if (st.stable === false) lines.push(`Last tested in the game in ${st.certified}, before this change.`);
  else lines.push(`Tested in the game in ${st.certified}.`);
  return lines.join(" ");
}

function status_tip(stability, b) {
  const note = stability && typeof stability.note === "string" ? stability.note.trim() : "";
  return () => [
    h("div", { class: `tiphead st-${b.kind}` }, status_icon(b.icon), h("span", null, b.label)),
    h("div", { class: "tiptext" }, stamp_text(stability)),
    note ? h("div", { class: "tiptext tipnote" }, note) : null,
  ];
}

export function status_mark(stability) {
  const b = badge_info(stability);
  if (!b.show) return null;
  return h("span", { class: `smark st-${b.kind}`, title: b.label }, status_icon(b.icon), h("span", null, b.label));
}

export function status_button(stability, label) {
  const b = badge_info(stability);
  if (!b.show) return null;
  const btn = h(
    "button",
    { type: "button", class: `sb st-${b.kind}`, "data-badge": b.state, "aria-label": `${b.label}: ${label}` },
    status_icon(b.icon),
    b.tag ? h("span", { class: "sbtag" }, b.tag) : null,
  );
  return wire(btn, status_tip(stability, b));
}

function scrolled() {
  const a = document.activeElement;
  if (owner && !held && owner.contains(a) && a.matches("input:focus-visible")) place(owner);
  else hide();
}

export function start() {
  window.addEventListener("scroll", scrolled, { passive: true, capture: true });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") hide();
  });
  document.addEventListener("pointerdown", (e) => {
    if (held && !box().contains(e.target)) hide();
  }, true);
}
