// Dictation in the editor. Mizan itself listens to the microphone, finds sentences at
// pauses and turns them into text on this computer (whisper.cpp); the page only
// starts and stops it and receives the finished text as events. Nothing is recorded
// to disk and nothing leaves the computer.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useCallback, useEffect, useRef, useState } from "react";

export type DictationState = "idle" | "starting" | "listening" | "error";
export interface Transcript { text: string; audio_ms: number; took_ms: number }

/** Listens while started and calls `onText` with each sentence. */
export function useDictation(lang: "ar" | "fr", onText: (text: string) => void, onError: (err: unknown) => void) {
  const [state, setState] = useState<DictationState>("idle");
  const [pending, setPending] = useState(0);
  const [level, setLevel] = useState(0);
  const [last, setLast] = useState<Transcript | null>(null);
  const [since, setSince] = useState<number | null>(null);
  const cb = useRef({ onText, onError });
  cb.current = { onText, onError };

  useEffect(() => {
    const offs: Promise<UnlistenFn>[] = [
      listen<number>("dictation-level", (e) => setLevel(e.payload)),
      listen("dictation-listening", () => setState("listening")),
      listen("dictation-stopped", () => { setState((s) => (s === "error" ? s : "idle")); setLevel(0); }),
      listen<{ pending: number; working: boolean }>("dictation-work", (e) => {
        setPending(e.payload.pending);
        setSince(e.payload.working ? Date.now() : null);
      }),
      listen<Transcript>("dictation-text", (e) => {
        setLast(e.payload);
        if (e.payload.text.trim()) cb.current.onText(e.payload.text.trim());
      }),
      listen<{ code: string; detail: string | null }>("dictation-error", (e) => {
        if (e.payload.code === "microphone") setState("error");
        cb.current.onError(e.payload);
      }),
    ];
    return () => { offs.forEach((p) => p.then((off) => off()).catch(() => {})); };
  }, []);

  const start = useCallback(async () => {
    setState("starting");
    try { await invoke("dictation_start", { lang }); }
    catch (err) { setState("error"); cb.current.onError(err); }
  }, [lang]);

  const stop = useCallback(() => {
    void invoke("dictation_stop").catch(() => {});
    setState("idle");
    setLevel(0);
  }, []);

  // Leaving the editor stops listening (sentences already said are still written).
  useEffect(() => () => { void invoke("dictation_stop").catch(() => {}); }, []);

  return { state, pending, level, last, since, start, stop };
}

const NEW_PARAGRAPH = /^(سطر جديد|فقرة جديدة|à la ligne|nouveau paragraphe|nouvelle ligne)[.،,!؟?]*$/i;

/** Splits dictated text on spoken "new paragraph" commands. */
export function spokenParts(text: string): { text: string; newParagraph: boolean }[] {
  const words = /(سطر جديد|فقرة جديدة|à la ligne|nouveau paragraphe|nouvelle ligne)[.،,!؟?]*/gi;
  const out: { text: string; newParagraph: boolean }[] = [];
  let last = 0;
  for (const m of text.matchAll(words)) {
    const before = text.slice(last, m.index).trim();
    if (before) out.push({ text: before, newParagraph: false });
    out.push({ text: "", newParagraph: true });
    last = (m.index ?? 0) + m[0].length;
  }
  const rest = text.slice(last).trim();
  if (rest && !NEW_PARAGRAPH.test(rest)) out.push({ text: rest, newParagraph: false });
  return out;
}
