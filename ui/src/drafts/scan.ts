// Text from a photo or a PDF: the file is chosen, large photos are shrunk in the page
// (enough for reading text, much less to send), and after consent the app sends it
// to the vendor's server, which returns paragraphs.
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type { Body } from "./model";

export interface ChosenFile { name: string; mime: string; size: number; data: string }

const MAX_SIDE = 2600;

/** Photos above ~1.5 MB or 2600 px are re-encoded as JPEG at most 2600 px wide. */
async function shrink(file: ChosenFile): Promise<ChosenFile> {
  if (!file.mime.startsWith("image/") || file.mime === "image/tiff") return file;
  const bytes = Uint8Array.from(atob(file.data), (c) => c.charCodeAt(0));
  const bitmap = await createImageBitmap(new Blob([bytes], { type: file.mime }));
  const scale = Math.min(1, MAX_SIDE / Math.max(bitmap.width, bitmap.height));
  if (scale === 1 && file.size < 1_500_000) return file;
  const canvas = document.createElement("canvas");
  canvas.width = Math.round(bitmap.width * scale);
  canvas.height = Math.round(bitmap.height * scale);
  const ctx = canvas.getContext("2d");
  if (!ctx) return file;
  ctx.fillStyle = "#fff";
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  ctx.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
  const data = canvas.toDataURL("image/jpeg", 0.86).split(",")[1];
  return { ...file, mime: "image/jpeg", data, size: Math.round((data.length * 3) / 4) };
}

/** Asks for a photo or PDF; null when the user cancels. */
export async function chooseScan(): Promise<ChosenFile | null> {
  const path = await open({ multiple: false, directory: false, filters: [{ name: "Images / PDF", extensions: ["jpg", "jpeg", "png", "webp", "bmp", "tif", "tiff", "pdf"] }] });
  if (!path || Array.isArray(path)) return null;
  return shrink(await invoke<ChosenFile>("ocr_read", { path }));
}

export const readScan = (file: ChosenFile) => invoke<string[][]>("ocr_scan", { name: file.name, mime: file.mime, data: file.data });

/** Arabic when most letters are Arabic. */
export function scanLang(pages: string[][]): "ar" | "fr" {
  const text = pages.flat().join(" ");
  const arabic = (text.match(/[؀-ۿ]/g) ?? []).length;
  const latin = (text.match(/[A-Za-zÀ-ÿ]/g) ?? []).length;
  return arabic >= latin ? "ar" : "fr";
}

/** One justified paragraph per paragraph found; empty pages are skipped. */
export function scanBody(pages: string[][]): Body {
  const blocks = pages.flat().filter((p) => p.trim()).map((t) => ({ k: "p" as const, a: "justify" as const, r: [{ t }] }));
  return { v: 1, blocks: blocks.length ? blocks : [{ k: "p", a: "start", r: [] }] };
}
