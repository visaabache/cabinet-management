// Header on scroll, gentle reveals, and the "send me the link" button on phones.
(() => {
  const top = document.getElementById("top");
  const onScroll = () => top.classList.toggle("scrolled", scrollY > 24);
  onScroll();
  addEventListener("scroll", onScroll, { passive: true });

  const io = "IntersectionObserver" in window ? new IntersectionObserver((entries) => {
    for (const e of entries) if (e.isIntersecting) { e.target.classList.add("in"); io.unobserve(e.target); }
  }, { rootMargin: "0px 0px -8% 0px" }) : null;
  document.querySelectorAll(".reveal").forEach((el) => io ? io.observe(el) : el.classList.add("in"));

  const t = JSON.parse(document.getElementById("i18n").textContent);
  document.querySelectorAll("[data-share]").forEach((b) => b.addEventListener("click", async () => {
    const page = location.href.split("#")[0];
    try {
      if (navigator.share) { await navigator.share({ title: t.title, url: page }); return; }
      await navigator.clipboard.writeText(page);
      b.querySelector("[data-share-label]").textContent = t.shared;
    } catch { /* closed or not allowed */ }
  }));

  // Live conflict check: the same phonetic matching as the app (conflicts.rs), on a
  // fictitious firm. Arabic and Latin spellings meet through a shared skeleton.
  const input = document.getElementById("try-name");
  if (!input) return;
  const list = document.getElementById("try-results");
  const norm = (s) => s.normalize("NFD").replace(/[\u064B-\u0652\u0670\u0640\u0300-\u036f]/g, "")
    .replace(/[أإآٱ]/g, "ا").replace(/[ىئ]/g, "ي").replace(/ة/g, "ه").replace(/ؤ/g, "و").toLowerCase().replace(/\s+/g, " ").trim();
  const legal = new Set(["societe", "ste", "sarl", "sarlau", "sa", "sas", "snc", "group", "groupe", "company", "ltd", "inc", "شركه", "مؤسسه", "مجموعه"]);
  const ar = { "ب": "b", "پ": "b", "ت": "t", "ط": "t", "ث": "t", "ج": "j", "ح": "h", "ه": "h", "خ": "k", "ق": "k", "ك": "k", "د": "d", "ض": "d", "ذ": "d", "ر": "r", "ز": "z", "ظ": "z", "س": "s", "ص": "s", "ش": "x", "غ": "g", "گ": "g", "ڭ": "g", "ف": "f", "ڤ": "f", "ل": "l", "م": "m", "ن": "n" };
  const word = (w) => {
    let out = [];
    if (/[\u0600-\u06FF]/.test(w)) {
      const chars = [...w];
      const start = chars.length > 3 && chars[0] === "ا" && chars[1] === "ل" ? 2 : 0;
      for (const c of chars.slice(start)) if (ar[c]) out.push(ar[c]);
    } else {
      for (let i = 0; i < w.length; i++) {
        const c = w[i], n = w[i + 1];
        if ((c === "s" || c === "c") && n === "h") { out.push("x"); i++; }
        else if ("kgtdp".includes(c) && n === "h") { out.push({ k: "k", g: "g", t: "t", d: "d", p: "f" }[c]); i++; }
        else if (c === "d" && n === "j") { out.push("j"); i++; }
        else if (c === "c" && "eiy".includes(n || "")) out.push("s");
        else if ("cqk".includes(c)) out.push("k");
        else if (c === "x") out.push("k", "s");
        else if (c === "p") out.push("b");
        else if (c === "v") out.push("f");
        else if (/[a-z]/.test(c) && !"aeiouyw".includes(c)) out.push(c);
      }
    }
    out = out.filter((c, i) => c !== out[i - 1]);
    if (out.length > 1 && out[out.length - 1] === "h") out.pop();
    return out.join("");
  };
  const skel = (name) => norm(name).split(/[\s\-'’.,]+/).filter((w) => w && !["el", "al", "l", "d"].includes(w) && !legal.has(w)).map(word).filter(Boolean);
  const lev = (a, b) => { let p = [...Array(b.length + 1).keys()]; for (let i = 0; i < a.length; i++) { const c = [i + 1]; for (let j = 0; j < b.length; j++) c[j + 1] = Math.min(p[j] + (a[i] !== b[j]), p[j + 1] + 1, c[j] + 1); p = c; } return p[b.length]; };
  const sim = (a, b) => { const n = Math.max(a.length, b.length); return n ? 1 - lev(a, b) / n : 0; };
  const wsim = (a, b) => a === b ? 1 : (a.length <= 2 || b.length <= 2) ? 0 : (sim(a, b) >= .75 ? sim(a, b) : 0);
  const score = (q, c, org) => {
    if (!q.length || !c.length) return 0;
    const used = c.map(() => false); let m = 0;
    for (const w of q) { let bi = -1, bs = 0; c.forEach((cw, i) => { if (!used[i]) { const s = wsim(w, cw); if (s > bs) { bs = s; bi = i; } } }); if (bi >= 0) { used[bi] = true; m += bs; } }
    let best = m / Math.max(q.length, c.length);
    const join = (x) => [...x.join("")].filter((ch, i, a) => ch !== a[i - 1]).join("");
    const jq = join(q), jc = join(c);
    if (jq.length >= 3 && jc.length >= 3) { const s = sim(jq, jc); if (s >= .9) best = Math.max(best, s); }
    if (org && q.every((w) => w.length >= 3 && c.some((cw) => wsim(w, cw) >= .9))) best = Math.max(best, .75);
    return best;
  };
  const esc = (s) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));
  const render = () => {
    const q = input.value.trim();
    if (q.length < 2) { list.innerHTML = `<li class="hint">${esc(t.w.hint)}</li>`; return; }
    const qs = skel(q), qn = norm(q);
    const hits = t.people.map((p) => {
      const exact = norm(p.ar) === qn || norm(p.lat) === qn;
      const s = exact ? 1 : Math.max(score(qs, skel(p.ar), p.org), score(qs, skel(p.lat), p.org));
      return { p, s };
    }).filter((h) => h.s >= .6).sort((a, b) => (b.p.role === "adverse") - (a.p.role === "adverse") || b.s - a.s);
    if (!hits.length) { list.innerHTML = `<li class="clear">${esc(t.w.empty)}</li>`; return; }
    list.innerHTML = hits.map(({ p, s }) => {
      const kind = p.role === "adverse" ? "conflict" : p.role === "client" ? "client" : "other";
      return `<li class="${kind}"><div><b>${esc(p.ar)}</b> <span dir="ltr">${esc(p.lat)}</span></div><small>${esc(t.w[kind])} · ${esc(p.matter[t.lang])} · ${Math.round(s * 100)}% ${esc(t.w.match)}</small></li>`;
    }).join("");
  };
  input.addEventListener("input", render);
  document.querySelectorAll("[data-try]").forEach((b) => b.addEventListener("click", () => { input.value = b.dataset.try; render(); input.focus(); }));
  render();
})();
