import { $, h, fill } from "./dom.js";
import { score_tip_badges } from "./scores.js";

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

export function tip_button(label, content, badge) {
  const make_tip = with_badge(content, badge);
  const b = h("button", { type: "button", class: "qb", "aria-label": `About ${label}` }, "?");
  b.addEventListener("mouseenter", () => show(b, make_tip));
  b.addEventListener("mouseleave", () => leave(b));
  b.addEventListener("focus", () => show(b, make_tip));
  b.addEventListener("blur", () => leave(b));
  b.addEventListener("click", () => (owner === b ? hide() : show(b, make_tip)));
  return b;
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
