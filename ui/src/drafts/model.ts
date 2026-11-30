// A draft's body: blocks of runs, never HTML (see crates/cabinet-core/src/drafts.rs).
// The editor is a contentEditable sheet; these functions move between the model and
// the DOM using only text nodes and a fixed set of elements, so nothing in a body can
// become markup or script.

export type BlockKind = "h1" | "h2" | "p";
export type Align = "start" | "center" | "end" | "justify";
export interface Run { t: string; b?: boolean; i?: boolean; u?: boolean }
export interface Block { k: BlockKind; a: Align; r: Run[] }
export interface Body { v: 1; blocks: Block[] }

export const emptyBody = (): Body => ({ v: 1, blocks: [{ k: "p", a: "start", r: [] }] });

export function parseBody(text: unknown): Body {
  try {
    const b = typeof text === "string" ? JSON.parse(text) : text;
    if (b && b.v === 1 && Array.isArray(b.blocks)) return b as Body;
  } catch { /* fall through */ }
  return emptyBody();
}

const TAG: Record<BlockKind, string> = { h1: "H2", h2: "H3", p: "P" };

/** Fills `root` with the body's blocks (text only, via textContent). */
export function renderInto(root: HTMLElement, body: Body) {
  root.replaceChildren(...body.blocks.map(blockElement));
}

export function blockElement(block: Block): HTMLElement {
  const el = document.createElement(TAG[block.k] ?? "P");
  el.style.textAlign = block.a === "start" ? "" : block.a;
  const runs = block.r.filter((r) => r.t.length > 0);
  if (runs.length === 0) el.appendChild(document.createElement("br"));
  for (const run of runs) {
    const parts = run.t.split("\n");
    parts.forEach((part, i) => {
      if (i > 0) el.appendChild(document.createElement("br"));
      if (!part) return;
      let node: Node = document.createTextNode(part);
      if (run.u) { const u = document.createElement("u"); u.appendChild(node); node = u; }
      if (run.i) { const e = document.createElement("i"); e.appendChild(node); node = e; }
      if (run.b) { const b = document.createElement("b"); b.appendChild(node); node = b; }
      el.appendChild(node);
    });
  }
  return el;
}

function alignOf(el: HTMLElement): Align {
  const a = (el.style.textAlign || el.getAttribute("align") || "").toLowerCase();
  if (a === "center") return "center";
  if (a === "justify") return "justify";
  if (a === "right" || a === "left") {
    // execCommand writes physical sides; convert back to start/end for this direction.
    const rtl = getComputedStyle(el).direction === "rtl";
    return (a === "right") === rtl ? "start" : "end";
  }
  if (a === "end") return "end";
  return "start";
}

function kindOf(el: Element): BlockKind {
  const tag = el.tagName;
  if (tag === "H1" || tag === "H2") return "h1";
  if (/^H[3-6]$/.test(tag)) return "h2";
  return "p";
}

function pushRun(runs: Run[], t: string, b: boolean, i: boolean, u: boolean) {
  if (!t) return;
  const last = runs[runs.length - 1];
  if (last && !!last.b === b && !!last.i === i && !!last.u === u) { last.t += t; return; }
  const run: Run = { t };
  if (b) run.b = true;
  if (i) run.i = true;
  if (u) run.u = true;
  runs.push(run);
}

function collectRuns(node: Node, runs: Run[], b: boolean, i: boolean, u: boolean) {
  for (const child of Array.from(node.childNodes)) {
    if (child.nodeType === Node.TEXT_NODE) {
      pushRun(runs, (child.textContent ?? "").replace(/[\u0000-\u0008\u000b-\u001f\u007f]/g, ""), b, i, u);
    } else if (child instanceof HTMLElement) {
      const tag = child.tagName;
      if (tag === "BR") { pushRun(runs, "\n", b, i, u); continue; }
      const style = child.style;
      const nb = b || tag === "B" || tag === "STRONG" || Number(style.fontWeight) >= 600 || style.fontWeight === "bold";
      const ni = i || tag === "I" || tag === "EM" || style.fontStyle === "italic";
      const nu = u || tag === "U" || style.textDecorationLine.includes("underline") || style.textDecoration.includes("underline");
      collectRuns(child, runs, nb, ni, nu);
    }
  }
}

const BLOCK_TAGS = new Set(["P", "DIV", "H1", "H2", "H3", "H4", "H5", "H6", "LI", "BLOCKQUOTE"]);

/** Reads the editor's DOM back into a body. */
export function readFrom(root: HTMLElement): Body {
  const blocks: Block[] = [];
  let loose: Run[] = [];
  const flushLoose = () => {
    if (loose.length) blocks.push({ k: "p", a: "start", r: loose });
    loose = [];
  };
  const visit = (el: HTMLElement) => {
    // A block holding other blocks (e.g. a pasted list): read its children instead.
    if (Array.from(el.children).some((c) => BLOCK_TAGS.has(c.tagName))) {
      for (const c of Array.from(el.childNodes)) {
        if (c instanceof HTMLElement && BLOCK_TAGS.has(c.tagName)) visit(c);
        else if (c.nodeType === Node.TEXT_NODE && c.textContent?.trim()) blocks.push({ k: "p", a: "start", r: [{ t: c.textContent }] });
      }
      return;
    }
    const runs: Run[] = [];
    collectRuns(el, runs, false, false, false);
    // A trailing <br> is how browsers keep an empty line open; it is not content.
    const last = runs[runs.length - 1];
    if (last && last.t.endsWith("\n")) { last.t = last.t.slice(0, -1); if (!last.t) runs.pop(); }
    blocks.push({ k: kindOf(el), a: alignOf(el), r: runs });
  };
  for (const node of Array.from(root.childNodes)) {
    if (node instanceof HTMLElement && BLOCK_TAGS.has(node.tagName)) { flushLoose(); visit(node); }
    else if (node.nodeType === Node.TEXT_NODE) pushRun(loose, node.textContent ?? "", false, false, false);
    else if (node instanceof HTMLElement) collectRuns(node, loose, false, false, false);
  }
  flushLoose();
  if (blocks.length === 0) blocks.push({ k: "p", a: "start", r: [] });
  return { v: 1, blocks };
}

export const plainText = (body: Body) => body.blocks.map((b) => b.r.map((r) => r.t).join("")).join("\n");

/** Number of words, for the status line. */
export const wordCount = (body: Body) => plainText(body).split(/\s+/).filter(Boolean).length;
