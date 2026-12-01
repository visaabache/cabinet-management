// Mizan website (static pages) and one service: reading text from a photo or a PDF
// (OCR) for the desktop app, through Google Gemini (secret GEMINI_API_KEY, free tier
// from Google AI Studio, no card) or Google Cloud Vision (secret GOOGLE_VISION_KEY).
// Gemini is used when its key is set.
//
// Only Mizan installations with a valid licence may use it: each request carries the
// licence, whose Ed25519 signature is checked against the vendor's public key. The
// Google key is a Cloudflare secret (GOOGLE_VISION_KEY) and never reaches the app.
// Images and text pass through without being stored or logged.

export const VENDOR_PUBLIC_KEY = "53366da312a92e3d6ef6adbd0039d82830d32e707d3b888d23269d2335b5b320";
const GRACE_DAYS = 14;
const MAX_BASE64 = 14 * 1024 * 1024; // about 10 MB of file
const MAX_PDF_PAGES = 30;

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (url.pathname === "/api/ocr") return ocr(request, env);
    return env.ASSETS.fetch(request);
  },
};

const json = (status, body) => new Response(JSON.stringify(body), {
  status, headers: { "content-type": "application/json; charset=utf-8", "cache-control": "no-store" },
});

function b64urlBytes(s) {
  const b64 = s.replace(/-/g, "+").replace(/_/g, "/") + "===".slice((s.length + 3) % 4);
  return Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
}
const hexBytes = (h) => Uint8Array.from(h.match(/../g), (x) => parseInt(x, 16));

/** The licence's content when its signature is the vendor's and it is not expired. */
export async function verifyLicense(text, keyHex = VENDOR_PUBLIC_KEY, today = new Date()) {
  const m = /^MIZAN-1\.([A-Za-z0-9_-]+)\.([A-Za-z0-9_-]+)$/.exec((text || "").trim());
  if (!m) return null;
  try {
    const payload = b64urlBytes(m[1]);
    const sig = b64urlBytes(m[2]);
    const key = await crypto.subtle.importKey("raw", hexBytes(keyHex), { name: "Ed25519" }, false, ["verify"]);
    if (!(await crypto.subtle.verify("Ed25519", key, sig, payload))) return null;
    const lic = JSON.parse(new TextDecoder().decode(payload));
    const end = new Date(`${lic.expires}T23:59:59Z`);
    if (Number.isNaN(end.getTime())) return null;
    end.setUTCDate(end.getUTCDate() + GRACE_DAYS);
    return end >= today ? lic : null;
  } catch {
    return null;
  }
}

/** Paragraphs of one page of Vision's fullTextAnnotation, lines rejoined. */
export function pageParagraphs(page) {
  const out = [];
  for (const block of page.blocks ?? []) {
    for (const para of block.paragraphs ?? []) {
      let text = "";
      for (const word of para.words ?? []) {
        for (const sym of word.symbols ?? []) {
          text += sym.text ?? "";
          const brk = sym.property?.detectedBreak?.type;
          if (brk === "SPACE" || brk === "SURE_SPACE" || brk === "EOL_SURE_SPACE" || brk === "LINE_BREAK") text += " ";
          else if (brk === "HYPHEN") text += "";
        }
      }
      text = text.replace(/\s+/g, " ").replace(/\s+([،,.:؛;!?؟)])/g, "$1").trim();
      if (text) out.push(text);
    }
  }
  return out;
}

/** Google's own error (e.g. API not enabled, billing off), passed on to the app. */
class VisionError extends Error {
  constructor(status, message) { super(message); this.status = status; }
}

async function vision(env, path, body) {
  const r = await fetch(`https://vision.googleapis.com/v1/${path}?key=${encodeURIComponent(env.GOOGLE_VISION_KEY)}`, {
    method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body),
  });
  const data = await r.json().catch(() => ({}));
  const err = data.error ?? data.responses?.[0]?.error ?? data.responses?.[0]?.responses?.[0]?.error;
  if (!r.ok || err) throw new VisionError(r.status, err?.message ?? `HTTP ${r.status}`);
  return data;
}

const PAGE_MARK = "<<<PAGE>>>";
const GEMINI_PROMPT = `Transcribe all the text in this document exactly as written, handwriting included. \
The text is mostly Arabic or French (Moroccan legal documents). Keep the original language and spelling; \
do not translate, summarise, correct or add anything. Write one paragraph per line group and separate \
paragraphs with one empty line. Between pages write a line containing only ${PAGE_MARK}. \
If a word is unreadable write […]. Output only the transcription.`;

/** Pages of paragraphs from Gemini's transcription. */
export function splitTranscript(text) {
  return text.replace(/^```[a-z]*\n?|```$/g, "").split(PAGE_MARK)
    .map((page) => page.split(/\n\s*\n/).map((p) => p.replace(/\s*\n\s*/g, " ").trim()).filter(Boolean));
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** One call to one model; throws VisionError with Google's status and message. */
async function geminiCall(env, model, mime, data) {
  const url = `https://generativelanguage.googleapis.com/v1beta/models/${encodeURIComponent(model)}:generateContent`;
  const body = JSON.stringify({
    contents: [{ role: "user", parts: [{ inline_data: { mime_type: mime, data } }, { text: GEMINI_PROMPT }] }],
    generationConfig: { temperature: 0 },
  });
  // Classic keys (AIza…) go in x-goog-api-key; if Google refuses a newer key that way,
  // it is retried as a bearer token.
  const send = (auth) => fetch(url, { method: "POST", headers: { "content-type": "application/json", ...auth }, body });
  let r = await send({ "x-goog-api-key": env.GEMINI_API_KEY });
  if ((r.status === 401 || r.status === 403) && !env.GEMINI_API_KEY.startsWith("AIza")) {
    r = await send({ authorization: `Bearer ${env.GEMINI_API_KEY}` });
  }
  const out = await r.json().catch(() => ({}));
  if (!r.ok || out.error) throw new VisionError(r.status, out.error?.message ?? `HTTP ${r.status}`);
  const text = (out.candidates?.[0]?.content?.parts ?? []).map((p) => p.text ?? "").join("");
  if (!text.trim()) throw new VisionError(200, out.candidates?.[0]?.finishReason ?? "empty answer");
  return text;
}

/**
 * Pages of paragraphs. When a model is busy (503), rate-limited (429) or missing (404),
 * the next model is tried, then the list again after a pause: free models are often
 * overloaded for a few seconds at a time.
 */
async function gemini(env, mime, data, wait = sleep) {
  const models = [...new Set([env.GEMINI_MODEL, "gemini-flash-latest", "gemini-flash-lite-latest", "gemini-2.5-flash"].filter(Boolean))];
  let last;
  for (let round = 0; round < 3; round++) {
    for (const model of models) {
      try {
        return splitTranscript(await geminiCall(env, model, mime, data));
      } catch (e) {
        last = e;
        if (![404, 429, 500, 503].includes(e.status)) throw e;
      }
    }
    await wait(2000 * (round + 1));
  }
  throw last;
}

async function ocr(request, env) {
  const provider = env.GEMINI_API_KEY ? "gemini" : env.GOOGLE_VISION_KEY ? "vision" : null;
  if (request.method !== "POST") return json(405, { error: "method", configured: !!provider, provider });
  if (!provider) return json(503, { error: "not_configured" });
  const lic = await verifyLicense(request.headers.get("x-mizan-license"), env.LICENSE_PUBLIC_KEY || VENDOR_PUBLIC_KEY);
  if (!lic) return json(403, { error: "license" });
  let input;
  try { input = await request.json(); } catch { return json(400, { error: "bad_request" }); }
  const { mime, data } = input ?? {};
  if (typeof data !== "string" || !data || data.length > MAX_BASE64) return json(413, { error: "too_large" });
  if (provider === "gemini") {
    if (!/^(image\/(jpeg|png|webp|gif|bmp|tiff)|application\/pdf)$/.test(mime)) return json(415, { error: "type" });
    try {
      return json(200, { pages: await gemini(env, mime, data, env.__wait), provider });
    } catch (e) {
      return json(502, { error: "gemini", status: e.status ?? 0, message: String(e.message ?? e).slice(0, 300) });
    }
  }
  const hints = { languageHints: ["ar", "fr"] };
  const features = [{ type: "DOCUMENT_TEXT_DETECTION" }];
  try {
    const pages = [];
    if (mime === "application/pdf") {
      // Vision reads at most 5 pages of a PDF per request; the first one tells how many there are.
      const read = async (want) => {
        const res = await vision(env, "files:annotate", { requests: [{ inputConfig: { content: data, mimeType: "application/pdf" }, features, imageContext: hints, pages: want }] });
        const file = res.responses?.[0] ?? {};
        for (const p of file.responses ?? []) pages.push(p.fullTextAnnotation?.pages?.[0] ? pageParagraphs(p.fullTextAnnotation.pages[0]) : []);
        return file.totalPages ?? 0;
      };
      const total = Math.min(await read([1]), MAX_PDF_PAGES);
      for (let first = 2; first <= total; first += 5) {
        await read(Array.from({ length: Math.min(5, total - first + 1) }, (_, i) => first + i));
      }
    } else if (/^image\/(jpeg|png|webp|gif|bmp|tiff)$/.test(mime)) {
      const res = await vision(env, "images:annotate", { requests: [{ image: { content: data }, features, imageContext: hints }] });
      for (const p of res.responses?.[0]?.fullTextAnnotation?.pages ?? []) pages.push(pageParagraphs(p));
    } else {
      return json(415, { error: "type" });
    }
    return json(200, { pages });
  } catch (e) {
    return json(502, { error: "vision", status: e.status ?? 0, message: String(e.message ?? e).slice(0, 300) });
  }
}
