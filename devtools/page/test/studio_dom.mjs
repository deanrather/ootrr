export class El {
  constructor(tag) {
    this.tagName = tag;
    this.childNodes = [];
    this.parentNode = null;
    this.attrs = {};
    this.dataset = {};
    this.style = {};
    this.className = "";
    this.hidden = false;
    this.disabled = false;
    this.value = "";
    this.data = "";
    this.listeners = {};
    const names = () => this.className.split(/\s+/).filter(Boolean);
    this.classList = {
      contains: c => names().includes(c),
      add: c => { if (!names().includes(c)) this.className = names().concat(c).join(" "); },
      remove: c => { this.className = names().filter(x => x !== c).join(" "); },
      toggle: (c, on) => {
        const want = on === undefined ? !names().includes(c) : !!on;
        this.classList[want ? "add" : "remove"](c);
        return want;
      }
    };
  }
  get id() { return this.attrs.id || ""; }
  get children() { return this.childNodes.filter(n => n.tagName !== "#text"); }
  getAttribute(k) { return k in this.attrs ? this.attrs[k] : null; }
  blur() { this.fire("blur"); }
  matches(part) {
    const m = /^([a-z]*)(?:#([\w-]+))?(?:\.([\w-]+))?(?:\[([\w-]+)(?:="([^"]*)")?\])?$/.exec(part);
    if (!m) throw new Error("unsupported selector " + part);
    const [, tag, id, cls, attr, want] = m;
    if (tag && this.tagName !== tag) return false;
    if (id && this.id !== id) return false;
    if (cls && !this.classList.contains(cls)) return false;
    if (!attr) return true;
    const got = attr.startsWith("data-") ? this.dataset[attr.slice(5).replace(/-([a-z])/g, (_, c) => c.toUpperCase())] : this.attrs[attr];
    return got !== undefined && (want === undefined || got === want);
  }
  querySelectorAll(sel) {
    let found = [this];
    for (const part of sel.trim().split(/\s+/)) {
      found = [...new Set(found.flatMap(e => e.all().filter(c => c.tagName !== "#text" && c.matches(part))))];
    }
    return found;
  }
  querySelector(sel) { return this.querySelectorAll(sel)[0] || null; }
  get textContent() { return this.tagName === "#text" ? this.data : this.childNodes.map(n => n.textContent).join(""); }
  set textContent(v) { this.replaceChildren(String(v)); }
  setAttribute(k, v) { this.attrs[k] = String(v); }
  appendChild(n) {
    n.remove();
    n.parentNode = this;
    this.childNodes.push(n);
    return n;
  }
  append(...ns) { for (const n of ns) this.appendChild(typeof n === "string" ? text(n) : n); }
  prepend(n) {
    this.appendChild(n);
    this.childNodes.unshift(this.childNodes.pop());
  }
  replaceChildren(...ns) {
    for (const n of this.childNodes) n.parentNode = null;
    this.childNodes = [];
    this.append(...ns);
  }
  remove() {
    if (this.parentNode) this.parentNode.childNodes = this.parentNode.childNodes.filter(n => n !== this);
    this.parentNode = null;
  }
  contains(n) { return n === this || this.childNodes.some(c => c.contains(n)); }
  focus() {}
  addEventListener(type, fn) { (this.listeners[type] = this.listeners[type] || []).push(fn); }
  removeEventListener(type, fn) { this.listeners[type] = (this.listeners[type] || []).filter(f => f !== fn); }
  fire(type, extra) {
    return Promise.all((this.listeners[type] || []).slice().map(fn => fn({ type, target: this, currentTarget: this, stopPropagation() {}, ...extra })));
  }
  click() { return this.disabled ? Promise.resolve() : this.fire("click"); }
  all(cls) {
    const kids = this.childNodes.flatMap(c => [c, ...c.all()]);
    return cls ? kids.filter(c => c.classList.contains(cls)) : kids;
  }
  one(cls) { return this.all(cls)[0]; }
}

export function text(v) {
  const n = new El("#text");
  n.data = String(v);
  return n;
}

export function makeDoc() {
  const doc = new El("#document");
  doc.createElement = tag => new El(tag);
  doc.createTextNode = text;
  doc.getElementById = id => doc.all().find(n => n.attrs.id === id) || null;
  return doc;
}
