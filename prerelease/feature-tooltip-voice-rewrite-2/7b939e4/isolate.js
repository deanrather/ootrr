(() => {
  const space = new URL(".", document.currentScript.src).pathname;
  const prefix = (proto, name) => {
    const real = proto[name];
    proto[name] = function (key, ...rest) {
      return real.call(this, `${space}${key}`, ...rest);
    };
  };
  const remove = Storage.prototype.removeItem;
  for (const name of ["getItem", "setItem", "removeItem"]) prefix(Storage.prototype, name);
  Storage.prototype.clear = function () {
    for (const key of Object.keys(this)) if (key.startsWith(space)) remove.call(this, key);
  };
  for (const name of ["open", "deleteDatabase"]) prefix(IDBFactory.prototype, name);
  addEventListener("DOMContentLoaded", () => {
    const bar = document.querySelector(".preview-bar");
    if (!bar) return;
    const fit = () => document.documentElement.style.setProperty("--preview-bar-h", `${bar.offsetHeight}px`);
    fit();
    if (window.ResizeObserver) new ResizeObserver(fit).observe(bar);
    else addEventListener("resize", fit);
  });
})();
