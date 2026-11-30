// Dictation in the editor: the microphone is read in the page, cut into sentences at
// each pause, and every sentence is turned into text by the app (whisper.cpp on this
// computer). Nothing is recorded to disk and nothing leaves the computer.
import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useRef, useState } from "react";

const RATE = 16_000;
const FRAME = 1024;                 // 64 ms
const PRE_ROLL = 5;                 // frames kept before speech starts (~320 ms)
const END_SILENCE = 12;             // ~770 ms of silence ends a sentence
const MIN_SPEECH = 6;               // ignore blips shorter than ~380 ms
const MAX_FRAMES = Math.floor((14 * RATE) / FRAME); // cut long sentences at ~14 s

export type DictationState = "idle" | "starting" | "listening" | "error";
export interface Transcript { text: string; audio_ms: number; took_ms: number }

function toBase64(frames: Float32Array[]): string {
  const len = frames.reduce((n, f) => n + f.length, 0);
  const pcm = new Int16Array(len);
  let at = 0;
  for (const f of frames) for (let i = 0; i < f.length; i++) pcm[at++] = Math.max(-1, Math.min(1, f[i])) * 0x7fff;
  const bytes = new Uint8Array(pcm.buffer);
  let s = "";
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(s);
}

/**
 * Listens to the microphone while `start()`ed and calls `onText` with each sentence.
 * `level` (0..1) drives the small meter next to the button.
 */
export function useDictation(lang: "ar" | "fr", onText: (text: string) => void, onError: (err: unknown) => void) {
  const [state, setState] = useState<DictationState>("idle");
  const [pending, setPending] = useState(0);
  const [level, setLevel] = useState(0);
  const [last, setLast] = useState<Transcript | null>(null);
  const [since, setSince] = useState<number | null>(null);
  const stopRef = useRef<(() => void) | null>(null);
  const queue = useRef<Promise<void>>(Promise.resolve());
  const cb = useRef({ onText, onError, lang });
  cb.current = { onText, onError, lang };

  const send = useCallback((frames: Float32Array[]) => {
    const audio = toBase64(frames);
    setPending((n) => n + 1);
    queue.current = queue.current.then(async () => {
      setSince(Date.now());
      try {
        // Never wait forever: after two minutes the sentence is given up and reported.
        const t = await Promise.race([
          invoke<Transcript>("dictation_transcribe", { audio, lang: cb.current.lang }),
          new Promise<never>((_, reject) => window.setTimeout(() => reject({ code: "dictation_timeout", detail: null }), 120_000)),
        ]);
        setLast(t);
        if (t.text.trim()) cb.current.onText(t.text.trim());
      } catch (err) {
        cb.current.onError(err);
      } finally {
        setSince(null);
        setPending((n) => n - 1);
      }
    });
  }, []);

  const stop = useCallback(() => {
    stopRef.current?.();
    stopRef.current = null;
    setState("idle");
    setLevel(0);
  }, []);

  const start = useCallback(async () => {
    if (stopRef.current) return;
    setState("starting");
    let stream: MediaStream;
    try {
      stream = await navigator.mediaDevices.getUserMedia({ audio: { channelCount: 1, echoCancellation: true, noiseSuppression: true, autoGainControl: true } });
    } catch (err) {
      setState("error");
      cb.current.onError({ code: "microphone" , detail: String(err) });
      return;
    }
    const ctx = new AudioContext({ sampleRate: RATE });
    const source = ctx.createMediaStreamSource(stream);
    const node = ctx.createScriptProcessor(FRAME, 1, 1);
    const mute = ctx.createGain();
    mute.gain.value = 0;

    // Voice activity: the noise floor follows the quietest frames (it drops at once and
    // rises slowly, so it keeps tracking a fan or traffic even during speech). Speech
    // starts well above it and ends when the level falls back near it (hysteresis).
    let floor = 0.01;
    const before: Float32Array[] = [];
    let speech: Float32Array[] | null = null;
    let voiced = 0;
    let quiet = 0;
    let meter = 0;

    node.onaudioprocess = (e) => {
      const frame = new Float32Array(e.inputBuffer.getChannelData(0));
      let sum = 0;
      for (let i = 0; i < frame.length; i++) sum += frame[i] * frame[i];
      const rms = Math.sqrt(sum / frame.length);
      floor = rms < floor ? rms : floor * 1.004;
      floor = Math.max(floor, 0.0008);
      const startsSpeech = rms > Math.max(0.01, floor * 3.2);
      const keepsSpeech = rms > Math.max(0.006, floor * 2);
      if (++meter % 3 === 0) setLevel(Math.min(1, rms * 12));

      if (!speech) {
        before.push(frame);
        if (before.length > PRE_ROLL) before.shift();
        if (startsSpeech) { speech = [...before]; before.length = 0; voiced = 1; quiet = 0; }
        return;
      }
      speech.push(frame);
      if (keepsSpeech) { voiced++; quiet = 0; } else quiet++;
      if (quiet >= END_SILENCE || speech.length >= MAX_FRAMES) {
        if (voiced >= MIN_SPEECH) send(speech);
        speech = null;
        voiced = 0;
        quiet = 0;
      }
    };
    source.connect(node);
    node.connect(mute);
    mute.connect(ctx.destination);
    setState("listening");

    stopRef.current = () => {
      if (speech && voiced >= MIN_SPEECH) send(speech);
      node.disconnect();
      source.disconnect();
      stream.getTracks().forEach((t) => t.stop());
      void ctx.close();
    };
  }, [send]);

  useEffect(() => () => { stopRef.current?.(); stopRef.current = null; }, []);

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
