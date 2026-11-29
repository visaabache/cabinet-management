// M5: documents of a matter (and all of them on one page). Files are added from the
// computer, stored encrypted, opened in their usual program, and replaced by new
// versions without losing the old ones.
import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { useEffect, useState, type FormEvent } from "react";
import { asUiError } from "../api";
import { useI18n } from "../App";
import { records, type Rec } from "../data";
import { dateText } from "../format";
import type { Lang } from "../i18n";
import { choiceLabel, fieldLabel, validationText } from "../labels";
import { Empty, PageHeader, SubList, useDelete, useList } from "./Records";

const KINDS = ["pleading", "judgment", "evidence", "contract", "correspondence", "power_of_attorney", "identity", "invoice", "other"];

const words: Record<Lang, Record<string, string>> = {
  ar: {
    title: "الوثائق", sub: "كل وثائق الملفات: المقالات والأحكام ووسائل الإثبات. تُحفظ مشفرة على هذا الحاسوب.",
    add: "وثيقة", choose: "اختيار الملف…", no_file: "لم يُختر أي ملف", save: "إضافة", cancel: "إلغاء", adding: "جارٍ الحفظ…",
    open: "فتح", version: "نسخة جديدة", copy: "حفظ نسخة", versions: "النسخ", v: "النسخة {n}", none: "لا توجد وثائق.",
    all_kinds: "كل الأنواع", search: "بحث في الوثائق…", note: "ملاحظة عن هذه النسخة (اختياري)", hint: "الحجم الأقصى 50 ميغابايت. يمكن إضافة PDF أو Word أو صور.",
  },
  fr: {
    title: "Documents", sub: "Tous les documents des dossiers : requêtes, jugements, pièces. Conservés chiffrés sur cet ordinateur.",
    add: "Document", choose: "Choisir le fichier…", no_file: "Aucun fichier choisi", save: "Ajouter", cancel: "Annuler", adding: "Enregistrement…",
    open: "Ouvrir", version: "Nouvelle version", copy: "Enregistrer une copie", versions: "Versions", v: "Version {n}", none: "Aucun document.",
    all_kinds: "Tous les types", search: "Rechercher un document…", note: "Note sur cette version (facultatif)", hint: "50 Mo maximum. PDF, Word ou images.",
  },
};

const fill = (s: string, v: Record<string, string | number>) => s.replace(/\{(\w+)\}/g, (_, k) => String(v[k] ?? ""));
const sizeText = (n: number) => n < 1024 * 1024 ? `${Math.max(1, Math.round(n / 1024))} KB` : `${(n / 1024 / 1024).toFixed(1)} MB`;
const fileFilters = [{ name: "Documents", extensions: ["pdf", "doc", "docx", "odt", "rtf", "txt", "xls", "xlsx", "jpg", "jpeg", "png", "tif", "tiff", "heic", "mp3", "m4a", "mp4", "zip"] }];

function useDocError() {
  const { lang, errorText } = useI18n();
  return (err: unknown) => {
    const e = asUiError(err);
    if (e.code === "validation" && e.detail) {
      const [field, code] = e.detail.split(":");
      return `${field === "file" ? fieldLabel(lang, "file_name") : fieldLabel(lang, field)}: ${validationText(lang, code)}`;
    }
    return errorText(e);
  };
}

function AddDocument({ matterId, onDone, onCancel }: { matterId: string; onDone: () => void; onCancel: () => void }) {
  const { lang } = useI18n();
  const w = words[lang];
  const errorOf = useDocError();
  const [path, setPath] = useState("");
  const [title, setTitle] = useState("");
  const [kind, setKind] = useState("other");
  const [docDate, setDocDate] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  async function choose() {
    const p = await open({ multiple: false, directory: false, filters: fileFilters });
    if (typeof p === "string") {
      setPath(p);
      if (!title) setTitle((p.split(/[\\/]/).pop() ?? "").replace(/\.[^.]+$/, ""));
    }
  }
  async function submit(e: FormEvent) {
    e.preventDefault();
    setBusy(true); setError("");
    try { await invoke("document_add", { matterId, path, title, kind, docDate: docDate || null }); onDone(); }
    catch (err) { setError(errorOf(err)); }
    setBusy(false);
  }

  return (
    <form onSubmit={submit} className="flex flex-col gap-3">
      <div className="flex items-center gap-2">
        <button type="button" className="btn-outline" onClick={choose}>{w.choose}</button>
        <bdi className="min-w-0 flex-1 truncate text-sm text-muted">{path.split(/[\\/]/).pop() || w.no_file}</bdi>
      </div>
      <div className="grid gap-3 sm:grid-cols-[1fr_200px_160px]">
        <input className="field" aria-label={fieldLabel(lang, "title")} placeholder={fieldLabel(lang, "title")} value={title} onChange={(e) => setTitle(e.target.value)} maxLength={200} />
        <select className="field" aria-label={fieldLabel(lang, "kind")} value={kind} onChange={(e) => setKind(e.target.value)}>
          {KINDS.map((k) => <option key={k} value={k}>{choiceLabel(lang, k)}</option>)}
        </select>
        <input type="date" className="field" aria-label={fieldLabel(lang, "doc_date")} value={docDate} onChange={(e) => setDocDate(e.target.value)} />
      </div>
      <p className="hint -mt-1">{w.hint}</p>
      {error && <p className="error" role="alert">{error}</p>}
      <div className="flex gap-2">
        <button className="btn-dark" disabled={busy || !path}>{busy ? w.adding : w.save}</button>
        <button type="button" className="btn-ghost" onClick={onCancel}>{w.cancel}</button>
      </div>
    </form>
  );
}

function DocumentRow({ doc, reload, showMatter, openMatter }: { doc: Rec; reload: () => void; showMatter?: boolean; openMatter?: (id: string) => void }) {
  const { lang } = useI18n();
  const w = words[lang];
  const errorOf = useDocError();
  const [error, setError] = useState("");
  const [versions, setVersions] = useState<Rec[] | null>(null);
  const remove = useDelete("document", reload);
  const run = (f: () => Promise<unknown>) => { setError(""); f().catch((e) => setError(errorOf(e))); };

  const openDoc = (versionId?: string) => run(() => invoke("document_open", { documentId: doc.id, versionId: versionId ?? null }));
  const copy = (versionId?: string, name?: string) => run(async () => {
    const dest = await save({ defaultPath: name ?? String(doc.file_name) });
    if (dest) await invoke("document_export", { documentId: doc.id, versionId: versionId ?? null, dest });
  });
  const newVersion = () => run(async () => {
    const p = await open({ multiple: false, directory: false, filters: fileFilters });
    if (typeof p !== "string") return;
    const note = window.prompt(w.note) ?? null;
    await invoke("document_add_version", { documentId: doc.id, path: p, note: note || null });
    reload();
    if (versions) setVersions(null);
  });
  const toggleVersions = () => {
    if (versions) return setVersions(null);
    records.list("document_version", { filter: ["document_id", doc.id] }).then((v) => setVersions(v.sort((a, b) => Number(b.version_no) - Number(a.version_no))));
  };

  return (
    <li className="py-3">
      <div className="flex items-start gap-4">
        <FileGlyph name={String(doc.file_name)} />
        <div className="min-w-0 flex-1">
          <button type="button" className="block max-w-full truncate text-start text-[15px] font-semibold hover:underline" onClick={() => openDoc()}>{String(doc.title)}</button>
          <small className="block truncate text-[13px] text-muted">
            {choiceLabel(lang, String(doc.kind))}
            {doc.doc_date ? ` · ${dateText(String(doc.doc_date), lang)}` : ""}
            {" · "}<bdi>{sizeText(Number(doc.size))}</bdi>
            {Number(doc.current_version) > 1 ? ` · ${fill(w.v, { n: Number(doc.current_version) })}` : ""}
            {showMatter && doc.matter_title ? <> · <button type="button" className="hover:underline" onClick={() => openMatter?.(String(doc.matter_id))}>{String(doc.matter_title)}</button></> : null}
          </small>
        </div>
        <div className="flex flex-none items-center gap-1 text-[13px]">
          <button type="button" className="btn-ghost h-8 px-2" onClick={() => openDoc()}>{w.open}</button>
          <button type="button" className="btn-ghost h-8 px-2" onClick={newVersion}>{w.version}</button>
          <button type="button" className="btn-ghost h-8 px-2" onClick={() => copy()}>{w.copy}</button>
          {Number(doc.current_version) > 1 && <button type="button" className="btn-ghost h-8 px-2" onClick={toggleVersions}>{w.versions}</button>}
          <button type="button" className="btn-ghost h-8 px-2 hover:text-oxblood" onClick={() => remove(doc.id)} aria-label="✕">✕</button>
        </div>
      </div>
      {error && <p className="error mt-2">{error}</p>}
      {versions && (
        <ul className="mt-2 ms-12 border-s border-line ps-4">
          {versions.map((v) => (
            <li key={v.id} className="flex items-center gap-3 py-1.5 text-[13.5px]">
              <span className="w-20 font-semibold">{fill(w.v, { n: Number(v.version_no) })}</span>
              <span className="min-w-0 flex-1 truncate text-muted"><bdi>{String(v.file_name)}</bdi>{v.note ? ` — ${String(v.note)}` : ""} · {dateText(new Date(Number(v.created_at)).toISOString().slice(0, 10), lang)}</span>
              <button type="button" className="btn-ghost h-7 px-2" onClick={() => openDoc(v.id)}>{w.open}</button>
              <button type="button" className="btn-ghost h-7 px-2" onClick={() => copy(v.id, String(v.file_name))}>{w.copy}</button>
            </li>
          ))}
        </ul>
      )}
    </li>
  );
}

/** A small typographic mark for the file type, in place of an icon. */
function FileGlyph({ name }: { name: string }) {
  const ext = (name.split(".").pop() ?? "").slice(0, 4).toUpperCase();
  const tone = ext === "PDF" ? "text-oxblood border-oxblood/30" : ext.startsWith("DOC") ? "text-[#2f4f7a] border-[#2f4f7a]/30" : "text-ink-soft border-line-strong";
  return <span className={`grid h-10 w-9 flex-none place-items-center rounded-sm border bg-sheet text-[10px] font-bold tracking-wider ${tone}`}>{ext || "—"}</span>;
}

export function MatterDocuments({ matterId }: { matterId: string }) {
  const { lang } = useI18n();
  const w = words[lang];
  const [rows, reload] = useList("document", { filter: ["matter_id", matterId] });
  const [adding, setAdding] = useState(false);
  return (
    <SubList title={w.title} addLabel={w.add} adding={adding} setAdding={setAdding}
      form={<AddDocument matterId={matterId} onDone={() => { setAdding(false); reload(); }} onCancel={() => setAdding(false)} />}>
      {rows?.length === 0 && !adding && <Empty text={w.none} />}
      <ul className="divide-y divide-line">{rows?.map((d) => <DocumentRow key={d.id} doc={d} reload={reload} />)}</ul>
    </SubList>
  );
}

export function DocumentsPage({ openMatter }: { openMatter: (id: string) => void }) {
  const { lang } = useI18n();
  const w = words[lang];
  const [search, setSearch] = useState("");
  const [kind, setKind] = useState("");
  const [rows, reload] = useList("document", { search, filter: kind ? ["kind", kind] : undefined, limit: 1000 });
  useEffect(reload, [reload]);
  return (
    <>
      <PageHeader title={w.title} sub={w.sub} />
      <div className="px-10 pb-12">
        <div className="mb-4 flex flex-wrap gap-3">
          <input type="search" className="field max-w-md" placeholder={w.search} value={search} onChange={(e) => setSearch(e.target.value)} />
          <select className="field w-auto" value={kind} onChange={(e) => setKind(e.target.value)} aria-label={fieldLabel(lang, "kind")}>
            <option value="">{w.all_kinds}</option>
            {KINDS.map((k) => <option key={k} value={k}>{choiceLabel(lang, k)}</option>)}
          </select>
        </div>
        <div className="card py-2">
          {rows?.length === 0 && <Empty text={w.none} />}
          <ul className="divide-y divide-line">{rows?.map((d) => <DocumentRow key={d.id} doc={d} reload={reload} showMatter openMatter={openMatter} />)}</ul>
        </div>
      </div>
    </>
  );
}
