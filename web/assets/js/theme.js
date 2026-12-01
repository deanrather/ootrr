import { h } from "./dom.js";

export const THEMES = [
  { id: "zelda_notes", label: "Zelda Notes" },
  { id: "hyrule", label: "Hyrule Royal" },
  { id: "slate", label: "Sheikah Dark" },
  { id: "system", label: "System" },
  { id: "nord", label: "Snowpeak (Nord)" },
  { id: "sunset", label: "Eldin Dusk" },
  { id: "paper", label: "Hylian Scroll" },
  { id: "terminal", label: "Ancient Terminal" },
  { id: "pinkblack", label: "Gerudo Neon" },
  { id: "win95", label: "Windows 95" },
  { id: "winxp", label: "Windows XP" },
  { id: "vista", label: "Windows Vista" },
  { id: "contrast", label: "High Contrast" },
];

const KEY = "ootrr.theme";
const DEFAULT = "zelda_notes";

function known(id) {
  return THEMES.some((t) => t.id === id);
}

function saved() {
  try {
    const v = localStorage.getItem(KEY);
    return v && known(v) ? v : DEFAULT;
  } catch {
    return DEFAULT;
  }
}

export function apply(id) {
  const root = document.documentElement;
  if (id === "system" || !known(id)) root.removeAttribute("data-theme");
  else root.setAttribute("data-theme", id);
}

function remember(id) {
  try {
    localStorage.setItem(KEY, id);
  } catch {
    return;
  }
}

export function start() {
  apply(saved());
}

export function mount() {
  const now = saved();
  const box = document.querySelector("#theme-slot") || document.querySelector(".top-in");
  if (!box || document.querySelector("#theme-pick")) return;
  const sel = h(
    "select",
    {
      id: "theme-pick",
      "aria-label": "Theme",
      onchange: () => {
        apply(sel.value);
        remember(sel.value);
      },
    },
    THEMES.map((t) => h("option", { value: t.id, selected: t.id === now }, t.label)),
  );
  box.replaceWith(h("label", { class: "mfield", for: "theme-pick" }, "Style", sel));
}
