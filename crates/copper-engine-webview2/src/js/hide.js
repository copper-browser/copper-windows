// Copper filter: element hiding for one compiled list (dnr.rs), run at
// document_start in the top frame. The compiler fills in the sheets,
// [G, S, T]:
//   G  generic sheets, [generation, css, unless-domains | 0]
//   S  "\n<domain>\t<generation>,<exact 0|1>,<sheet | -1> ..." lines, one
//      per domain: the site sheets (an index into T) and the site
//      exemptions (-1: an ignore-previous-rules for the site)
//   T  the site sheets' css, joined by U+0001
// A sheet holds on a page unless an exemption of a later generation does.
(() => {
  "use strict";
  const [G, S, T] = __COPPER_SHEETS__;
  const h = location.hostname.toLowerCase().replace(/\.$/, "");
  const suffixes = [];
  for (let s = h; s; ) {
    suffixes.push(s);
    const dot = s.indexOf(".");
    if (dot < 0) break;
    s = s.slice(dot + 1);
  }
  const own = new Set(suffixes);
  const on = (d) => (d[0] === "*" ? own.has(d.slice(1)) : d === h);
  let exempt = 0;
  const mine = [];
  for (const s of suffixes) {
    const key = "\n" + s + "\t";
    const at = S.indexOf(key);
    if (at < 0) continue;
    const end = S.indexOf("\n", at + 1);
    for (const entry of S.slice(at + key.length, end < 0 ? S.length : end).split(" ")) {
      const [g, exact, t] = entry.split(",").map(Number);
      if (exact && s !== h) continue;
      if (t < 0) exempt = Math.max(exempt, g);
      else mine.push([g, t]);
    }
  }
  let css = "";
  for (const [g, c, unless] of G) {
    if (g >= exempt && !(unless && unless.some(on))) css += c;
  }
  if (mine.length) {
    const sheets = T.split("\u0001");
    for (const [g, t] of mine) if (g >= exempt) css += sheets[t];
  }
  if (!css) return;
  const style = document.createElement("style");
  style.textContent = css;
  const add = () => {
    const root = document.head || document.documentElement;
    if (!root) return false;
    root.appendChild(style);
    return true;
  };
  if (!add()) {
    new MutationObserver((_, o) => {
      if (add()) o.disconnect();
    }).observe(document, { childList: true });
  }
})();
