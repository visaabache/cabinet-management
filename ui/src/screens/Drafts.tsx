// M12: drafts (المقالات). A lawyer picks a template, Mizan fills in the parties, the
// court and the file number from the matter, and the lawyer writes on a page that
// looks like the printed one. Saved as they type; exported to PDF or Word, or filed
// in the matter's documents (each filing becomes a new version).
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { api, asUiError } from "../api";
import { useI18n } from "../App";
import { contactName, records, today, type Rec } from "../data";
import { dateText } from "../format";
import type { Lang } from "../i18n";
import { BLANK, buildBody, TEMPLATES, type Template, type TemplateId } from "../drafts/templates";
import { parseBody, readFrom, renderInto, wordCount, type Body } from "../drafts/model";
import { spokenParts, useDictation } from "../drafts/dictation";
import { chooseScan, readScan, scanBody, scanLang, type ChosenFile } from "../drafts/scan";
import { listen } from "@tauri-apps/api/event";
import { Badge, Empty, PageHeader, SubList, useList } from "./Records";

const words: Record<Lang, Record<string, string>> = {
  ar: {
    title: "المقالات", sub: "المقالات والمذكرات والإنذارات: تختارون نموذجاً، ويملأ ميزان الأطراف والمحكمة ورقم الملف، وتكملون الباقي.",
    new: "مقال جديد", none: "لا توجد مقالات بعد.", search: "بحث في المقالات…", choose: "اختاروا نموذجاً", lang: "لغة المقال",
    doc_title: "عنوان المقال", matter: "الملف", no_matter: "بدون ملف", create: "إنشاء المقال", creating: "جارٍ الإنشاء…", cancel: "إلغاء",
    back: "رجوع", saved: "محفوظ", saving: "جارٍ الحفظ…", unsaved: "تعديلات غير محفوظة", save_failed: "تعذر الحفظ",
    words: "{n} كلمة", draft: "مسودة", final: "نهائي", pdf: "PDF", word: "Word", file: "حفظ في وثائق الملف",
    filed: "حُفظ PDF في وثائق الملف.", exported: "تم الحفظ.", exporting: "جارٍ الإنشاء…", next_blank: "الفراغ التالي",
    no_blank: "لا توجد فراغات «……» متبقية.", delete: "حذف المقال", confirm_delete: "حذف هذا المقال نهائياً؟",
    bold: "غليظ", italic: "مائل", underline: "تسطير", h1: "عنوان", h2: "عنوان فرعي", p: "فقرة",
    start: "محاذاة لليمين", center: "توسيط", end: "محاذاة لليسار", justify: "ضبط", undo: "تراجع", redo: "إعادة",
    hint: "كل «……» فراغ يجب ملؤه. اضغطوا «الفراغ التالي» للانتقال إليه.", filed_in: "في الملف: {m}",
    need_matter: "اربطوا المقال بملف لحفظه في وثائقه.", ar: "العربية", fr: "Français",
    from_scan: "من صورة أو PDF", insert_scan: "نص من صورة", scan_title: "قراءة النص من صورة أو PDF",
    scan_consent: "سيُرسَل الملف «{f}» عبر الإنترنت إلى خدمة الذكاء الاصطناعي من Google لقراءة النص (المكتوب باليد أو المطبوع). في النسخة المجانية من الخدمة قد تستعمل Google المحتوى لتحسين خدماتها. لا ترسلوا وثيقة سرية أو لا يسمح موكلكم بإرسالها.",
    scan_send: "إرسال وقراءة النص", scan_reading: "جارٍ قراءة النص… قد يستغرق ذلك دقيقة لملف PDF طويل.", scan_empty: "لم يُعثر على نص في هذا الملف.",
    scan_check: "راجعوا النص المقروء قبل استعماله: قد تخطئ القراءة في الخط اليدوي.",
    sec: "ث", waiting: "{n} في الانتظار", last_took: "آخر جملة ({a} ث من الكلام) استغرقت {t} ث", not_heard: "لم يُلتقط كلام واضح",
    dictate: "إملاء", stop_dictate: "إيقاف", listening: "يستمع… تكلموا بشكل طبيعي", writing: "يكتب…", model_title: "الإملاء الصوتي",
    model_text: "تتكلمون، وميزان يكتب في المقال. يعمل على هذا الحاسوب بدون إنترنت، وصوتكم لا يغادره ولا يُسجَّل. يُحمَّل نموذج اللغة مرة واحدة فقط.",
    model_get: "تحميل", precise: "دقيق", fast: "سريع", recommended: "موصى به لهذا الحاسوب", diagnose: "تشخيص", mb: "ميغابايت", in_use: "مستعمل الآن", use_this: "استعمال هذا النموذج",
    precise_about: "أدق في العربية الفصحى والفرنسية. يحتاج حاسوباً حديثاً.", fast_about: "أسرع بثلاث إلى أربع مرات، وأقل دقة. للحواسيب الأبطأ.",
    slow_hint: "الإملاء بطيء على هذا الحاسوب.", try_fast: "جربوا النموذج السريع", later: "لاحقاً", model_progress: "جارٍ التحميل… {d} من {t} ميغابايت", stop_download: "إيقاف التحميل",
    dictate_tip: "نصيحة: قولوا «سطر جديد» لبدء فقرة جديدة. اختاروا «……» بزر الفراغ التالي ثم أملوا لملئه.",
  },
  fr: {
    title: "Écrits", sub: "Requêtes, mémoires, mises en demeure : choisissez un modèle, Mizan remplit les parties, le tribunal et le numéro de dossier, vous complétez.",
    new: "Nouvel écrit", none: "Aucun écrit pour l'instant.", search: "Rechercher un écrit…", choose: "Choisissez un modèle", lang: "Langue de l'écrit",
    doc_title: "Titre", matter: "Dossier", no_matter: "Sans dossier", create: "Créer l'écrit", creating: "Création…", cancel: "Annuler",
    back: "Retour", saved: "Enregistré", saving: "Enregistrement…", unsaved: "Modifications non enregistrées", save_failed: "Échec de l'enregistrement",
    words: "{n} mots", draft: "Brouillon", final: "Définitif", pdf: "PDF", word: "Word", file: "Classer dans le dossier",
    filed: "PDF classé dans les documents du dossier.", exported: "Enregistré.", exporting: "Création…", next_blank: "Blanc suivant",
    no_blank: "Plus aucun blanc « …… » à compléter.", delete: "Supprimer l'écrit", confirm_delete: "Supprimer définitivement cet écrit ?",
    bold: "Gras", italic: "Italique", underline: "Souligné", h1: "Titre", h2: "Sous-titre", p: "Paragraphe",
    start: "Aligner à gauche", center: "Centrer", end: "Aligner à droite", justify: "Justifier", undo: "Annuler", redo: "Rétablir",
    hint: "Chaque « …… » est un blanc à compléter. « Blanc suivant » vous y amène.", filed_in: "Dossier : {m}",
    need_matter: "Rattachez l'écrit à un dossier pour le classer dans ses documents.", ar: "العربية", fr: "Français",
    from_scan: "Depuis une photo ou un PDF", insert_scan: "Texte d'une photo", scan_title: "Lire le texte d'une photo ou d'un PDF",
    scan_consent: "Le fichier « {f} » sera envoyé par Internet au service d'intelligence artificielle de Google pour en lire le texte (manuscrit ou imprimé). Dans la version gratuite du service, Google peut utiliser le contenu pour améliorer ses services. N'envoyez pas un document confidentiel ou que votre client ne vous autorise pas à transmettre.",
    scan_send: "Envoyer et lire le texte", scan_reading: "Lecture du texte… jusqu'à une minute pour un long PDF.", scan_empty: "Aucun texte trouvé dans ce fichier.",
    scan_check: "Relisez le texte lu avant de l'utiliser : la lecture de l'écriture manuscrite peut se tromper.",
    sec: "s", waiting: "{n} en attente", last_took: "dernière phrase ({a} s de parole) : {t} s", not_heard: "aucune parole claire captée",
    dictate: "Dicter", stop_dictate: "Arrêter", listening: "À l'écoute… parlez normalement", writing: "Écriture…", model_title: "Dictée vocale",
    model_text: "Vous parlez, Mizan écrit dans l'écrit. Fonctionne sur cet ordinateur sans Internet : votre voix n'en sort pas et n'est pas enregistrée. Le modèle de langue se télécharge une seule fois.",
    model_get: "Télécharger", precise: "Précis", fast: "Rapide", recommended: "recommandé pour cet ordinateur", diagnose: "Diagnostic", mb: "Mo", in_use: "Utilisé", use_this: "Utiliser ce modèle",
    precise_about: "Plus précis en arabe et en français. Demande un ordinateur récent.", fast_about: "Trois à quatre fois plus rapide, moins précis. Pour les ordinateurs plus lents.",
    slow_hint: "La dictée est lente sur cet ordinateur.", try_fast: "Essayer le modèle rapide", later: "Plus tard", model_progress: "Téléchargement… {d} sur {t} Mo", stop_download: "Arrêter",
    dictate_tip: "Astuce : dites « à la ligne » pour un nouveau paragraphe. Sélectionnez un « …… » avec Blanc suivant, puis dictez pour le remplir.",
  },
};

const fill = (s: string, v: Record<string, string | number>) => s.replace(/\{(\w+)\}/g, (_, k) => String(v[k] ?? ""));

/** Lets any screen (a matter, the dashboard) open a draft in the editor. */
export const DraftNav = createContext<(id: string) => void>(() => {});

export const templateName = (lang: Lang, id: unknown) =>
  id === "scan" ? (lang === "ar" ? "نص من صورة" : "Texte d'une photo")
    : TEMPLATES[lang].find((t) => t.id === id)?.name ?? TEMPLATES.ar.find((t) => t.id === id)?.name ?? "";

// ---------------------------------------------------------- filling templates

const longDate = (iso: string, lang: Lang) =>
  new Date(`${iso}T12:00:00`).toLocaleDateString(lang === "ar" ? "ar-MA" : "fr-MA", { day: "numeric", month: "long", year: "numeric" });

function identity(c: Rec | null, lang: Lang): string {
  const n = c?.id_number ? String(c.id_number) : "";
  if (!n) return "";
  const ar: Record<string, string> = { cin: "الحامل للبطاقة الوطنية للتعريف رقم", passport: "الحامل لجواز السفر رقم", residence: "الحامل لبطاقة الإقامة رقم", rc: "المسجلة بالسجل التجاري تحت رقم", ice: "ذات التعريف الموحد رقم", other: "رقم التعريف" };
  const fr: Record<string, string> = { cin: "titulaire de la CIN n°", passport: "titulaire du passeport n°", residence: "titulaire de la carte de séjour n°", rc: "immatriculée au RC sous le n°", ice: "ICE n°", other: "identifiant n°" };
  const words = lang === "ar" ? ar : fr;
  return `${words[String(c?.id_type ?? "other")] ?? words.other} ${n}`;
}

function partyName(c: Rec | null, lang: Lang): string {
  if (!c) return "";
  const name = lang === "fr" ? (c.name_latin as string) || (c.name_ar as string) : contactName(c);
  if (c.kind === "organization") return lang === "ar" ? `${name}، في شخص ممثلها القانوني` : `${name}, prise en la personne de son représentant légal`;
  return name;
}

const address = (c: Rec | null, lang: Lang) => [c?.address, c?.city].filter(Boolean).map(String).join(lang === "ar" ? "، " : ", ");

async function templateVars(matterId: string | null, lang: Lang): Promise<Record<string, string>> {
  const [status, firm] = await Promise.all([api.status(), api.firmProfile().catch(() => ({ name: "", logo: null }))]);
  const lawyer = (status.user_name ?? "").replace(/^(ذ\.|Me|Maître)\s*/, "");
  const vars: Record<string, string> = {
    firm: firm.name, lawyer, today: longDate(today(), lang), bar: "", city: "",
    lawyer_line: lawyer ? (lang === "ar" ? `ذ. ${lawyer}، محام بهيئة ${BLANK}` : `Me ${lawyer}, avocat au barreau de ${BLANK}`) : "",
  };
  if (!matterId) return vars;
  const matter = await records.get("matter", matterId);
  if (!matter) return vars;
  const parties = await records.list("matter_party", { filter: ["matter_id", matterId], limit: 200 });
  const contact = async (id: unknown) => (id ? records.get("contact", String(id)).catch(() => null) : null);
  const client = await contact(matter.client_id ?? parties.find((p) => p.role === "client")?.contact_id);
  const adverse = await Promise.all(parties.filter((p) => p.role === "adverse").map((p) => contact(p.contact_id)));
  const hearings = await records.list("hearing", { filter: ["matter_id", matterId], limit: 500 });
  const next = hearings.filter((h) => h.status === "scheduled" && String(h.held_on) >= today()).sort((a, b) => String(a.held_on).localeCompare(String(b.held_on)))[0];
  const join = lang === "ar" ? " و" : " et ";
  Object.assign(vars, {
    court: (matter.court as string) ?? "", file_no: (matter.court_file_no as string) ?? "", matter: String(matter.title ?? ""),
    lawyer: (matter.lead_lawyer as string) || lawyer,
    client: partyName(client, lang), client_identity: identity(client, lang), client_address: address(client, lang),
    adverse: adverse.filter(Boolean).map((c) => partyName(c, lang)).join(join),
    adverse_address: adverse.filter(Boolean).map((c) => address(c, lang)).filter(Boolean).join(join),
    hearing: next ? longDate(String(next.held_on), lang) : "",
  });
  if (matter.lead_lawyer) vars.lawyer_line = lang === "ar" ? `ذ. ${vars.lawyer}، محام بهيئة ${BLANK}` : `Me ${vars.lawyer}, avocat au barreau de ${BLANK}`;
  return vars;
}

// ---------------------------------------------------------------- new draft

function NewDraft({ matterId, onCreated, onCancel }: { matterId: string | null; onCreated: (id: string) => void; onCancel: () => void }) {
  const { lang: uiLang, errorText } = useI18n();
  const w = words[uiLang];
  const [lang, setLang] = useState<Lang>(uiLang);
  const [pick, setPick] = useState<TemplateId>("opening");
  const [title, setTitle] = useState("");
  const [matter, setMatter] = useState(matterId ?? "");
  const [matters, setMatters] = useState<Rec[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const list = TEMPLATES[lang];
  const chosen = list.find((t) => t.id === pick) ?? list[0];

  useEffect(() => {
    if (matterId) return;
    records.list("matter", { filter: ["status", "open"], limit: 2000 }).then(setMatters).catch(() => {});
  }, [matterId]);

  async function create() {
    setBusy(true); setError("");
    try {
      const vars = await templateVars(matter || null, lang);
      const body = buildBody(chosen, vars);
      const name = title.trim() || (chosen.id === "blank" ? (lang === "ar" ? "مقال" : "Écrit") : chosen.name);
      const rec = await records.create("draft", { matter_id: matter || null, title: name, template: chosen.id, lang, body: JSON.stringify(body) });
      onCreated(rec.id);
    } catch (err) {
      setError(errorText(asUiError(err)));
      setBusy(false);
    }
  }

  return (
    <div className="@container">
      <div className="mb-4 flex flex-wrap items-center gap-x-6 gap-y-3">
        <p className="eyebrow">{w.choose}</p>
        <div className="ms-auto flex items-center gap-2 text-[13.5px]">
          <span className="text-muted">{w.lang}</span>
          {(["ar", "fr"] as const).map((l) => (
            <button key={l} type="button" aria-pressed={lang === l} onClick={() => setLang(l)}
              className={`rounded-md border px-2.5 py-1 font-semibold ${lang === l ? "border-navy bg-navy text-white" : "border-line-strong bg-sheet text-ink-soft hover:border-navy/40"}`}>{w[l]}</button>
          ))}
        </div>
      </div>
      <ul className="grid gap-2.5 @md:grid-cols-2 @4xl:grid-cols-3" dir={lang === "ar" ? "rtl" : "ltr"}>
        {list.map((t: Template) => (
          <li key={t.id}>
            <button type="button" onClick={() => setPick(t.id)} aria-pressed={pick === t.id}
              className={`flex h-full w-full flex-col items-stretch justify-start rounded-md border px-4 py-3 text-start transition-colors ${pick === t.id ? "border-navy bg-white shadow-[inset_0_0_0_1px_var(--color-navy)]" : "border-line bg-sheet hover:border-line-strong hover:bg-white"}`}>
              <b className="display block text-[17px] text-navy">{t.name}</b>
              <span className="mt-0.5 block text-[13px] leading-relaxed text-muted">{t.about}</span>
            </button>
          </li>
        ))}
      </ul>
      <div className="mt-5 grid gap-4 @xl:grid-cols-2">
        <div>
          <label className="label" htmlFor="draft-title">{w.doc_title}</label>
          <input id="draft-title" className="field" value={title} placeholder={chosen.id === "blank" ? "" : chosen.name} onChange={(e) => setTitle(e.target.value)} maxLength={200} />
        </div>
        {!matterId && (
          <div>
            <label className="label" htmlFor="draft-matter">{w.matter}</label>
            <select id="draft-matter" className="field" value={matter} onChange={(e) => setMatter(e.target.value)}>
              <option value="">{w.no_matter}</option>
              {matters.map((m) => <option key={m.id} value={m.id}>{String(m.title)}{m.client_name ? ` — ${String(m.client_name)}` : ""}</option>)}
            </select>
          </div>
        )}
      </div>
      {error && <p className="error mt-3">{error}</p>}
      <div className="mt-5 flex gap-2">
        <button type="button" className="btn-primary" onClick={create} disabled={busy}>{busy ? w.creating : w.create}</button>
        <button type="button" className="btn-ghost" onClick={onCancel}>{w.cancel}</button>
      </div>
    </div>
  );
}

// ---------------------------------------------------------------- photo / PDF to text

/** Choose a file, ask for consent, read it: calls `onText` with the pages' paragraphs. */
function useScanFlow(onText: (pages: string[][], file: ChosenFile) => Promise<void> | void) {
  const { errorText } = useI18n();
  const [file, setFile] = useState<ChosenFile | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const start = async () => {
    setError("");
    try { const f = await chooseScan(); if (f) setFile(f); }
    catch (err) { setError(errorText(asUiError(err))); }
  };
  const send = async () => {
    if (!file) return;
    setBusy(true); setError("");
    try {
      const pages = await readScan(file);
      await onText(pages, file);
      setFile(null);
    } catch (err) { setError(errorText(asUiError(err))); }
    finally { setBusy(false); }
  };
  return { file, busy, error, start, send, cancel: () => { setFile(null); setError(""); } };
}

function ScanDialog({ flow, w }: { flow: ReturnType<typeof useScanFlow>; w: Record<string, string> }) {
  if (!flow.file && !flow.error) return null;
  return createPortal(
    <div className="fixed inset-0 z-50 grid place-items-center bg-navy/40 p-6" role="dialog" aria-modal="true">
      <div className="w-full max-w-lg rounded-lg border border-line bg-sheet p-6 shadow-2xl">
        <h2 className="sheet-title">{w.scan_title}</h2>
        {flow.file && <p className="mt-3 text-[14px] leading-relaxed text-ink-soft">{fill(w.scan_consent, { f: flow.file.name })}</p>}
        {flow.busy && <p className="mt-3 text-[13.5px] font-semibold text-[#7d6131]">{w.scan_reading}</p>}
        {flow.error && <p className="error mt-3">{flow.error}</p>}
        <div className="mt-5 flex gap-2">
          {flow.file && <button type="button" className="btn-primary" onClick={flow.send} disabled={flow.busy}>{w.scan_send}</button>}
          <button type="button" className="btn-ghost" onClick={flow.cancel} disabled={flow.busy}>{w.cancel}</button>
        </div>
      </div>
    </div>,
    document.body,
  );
}

/** «From a photo or PDF»: reads the file and opens the text as a new draft. */
function ScanToDraft({ matterId }: { matterId: string | null }) {
  const { lang: uiLang } = useI18n();
  const w = words[uiLang];
  const open = useContext(DraftNav);
  const flow = useScanFlow(async (pages, file) => {
    if (!pages.flat().some((p) => p.trim())) throw { code: "ocr_empty", detail: null };
    const title = file.name.replace(/\.[^.]+$/, "");
    const rec = await records.create("draft", { matter_id: matterId, title, template: "scan", lang: scanLang(pages), body: JSON.stringify(scanBody(pages)) });
    open(rec.id);
  });
  return (
    <>
      <button type="button" className="btn-outline" onClick={flow.start}>
        <svg viewBox="0 0 24 24" className="h-4 w-4" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round"><path d="M4 8V6a2 2 0 0 1 2-2h2M16 4h2a2 2 0 0 1 2 2v2M20 16v2a2 2 0 0 1-2 2h-2M8 20H6a2 2 0 0 1-2-2v-2M7 12h10" /></svg>
        {w.from_scan}
      </button>
      <ScanDialog flow={flow} w={w} />
    </>
  );
}

// ---------------------------------------------------------------- lists

function DraftRow({ d, showMatter }: { d: Rec; showMatter?: boolean }) {
  const { lang } = useI18n();
  const w = words[lang];
  const open = useContext(DraftNav);
  return (
    <li>
      <button type="button" onClick={() => open(d.id)} className="flex w-full items-center gap-4 px-1 py-3 text-start hover:bg-navy/[0.025]">
        <span className="grid h-10 w-9 flex-none place-items-center rounded-sm border border-line-strong bg-white font-serif text-[18px] font-bold text-navy">{d.lang === "fr" ? "É" : "م"}</span>
        <span className="min-w-0 flex-1">
          <b className="block truncate text-[15px] font-semibold">{String(d.title)}</b>
          <small className="block truncate text-[13px] text-muted">
            {[templateName(lang, d.template), showMatter && d.matter_title ? String(d.matter_title) : null, dateText(new Date(Number(d.created_at)).toISOString().slice(0, 10), lang)].filter(Boolean).join(" · ")}
          </small>
        </span>
        <Badge tone={d.status === "final" ? "green" : "brass"}>{d.status === "final" ? w.final : w.draft}</Badge>
      </button>
    </li>
  );
}

export function MatterDrafts({ matterId }: { matterId: string }) {
  const { lang } = useI18n();
  const w = words[lang];
  const open = useContext(DraftNav);
  const [rows] = useList("draft", { filter: ["matter_id", matterId], limit: 500 });
  const [adding, setAdding] = useState(false);
  return (
    <SubList title={w.title} addLabel={w.new} adding={adding} setAdding={setAdding}
      form={<NewDraft matterId={matterId} onCreated={open} onCancel={() => setAdding(false)} />}>
      {!adding && <div className="mb-3"><ScanToDraft matterId={matterId} /></div>}
      {rows?.length === 0 && !adding && <Empty text={w.none} />}
      <ul className="divide-y divide-line">{rows?.map((d) => <DraftRow key={d.id} d={d} />)}</ul>
    </SubList>
  );
}

export function DraftsPage() {
  const { lang } = useI18n();
  const w = words[lang];
  const open = useContext(DraftNav);
  const [search, setSearch] = useState("");
  const [adding, setAdding] = useState(false);
  const [rows] = useList("draft", { search, limit: 1000 });
  return (
    <>
      <PageHeader title={w.title} sub={w.sub} action={!adding && <><ScanToDraft matterId={null} /><button type="button" className="btn-primary" onClick={() => setAdding(true)}>+ {w.new}</button></>} />
      <div className="px-10 pb-12">
        {adding && <div className="card mb-6"><NewDraft matterId={null} onCreated={open} onCancel={() => setAdding(false)} /></div>}
        <input type="search" className="field mb-4 max-w-md" placeholder={w.search} value={search} onChange={(e) => setSearch(e.target.value)} />
        <div className="card py-2">
          {rows?.length === 0 && <Empty text={w.none} />}
          <ul className="divide-y divide-line">{rows?.map((d) => <DraftRow key={d.id} d={d} showMatter />)}</ul>
        </div>
      </div>
    </>
  );
}

// ---------------------------------------------------------------- editor

type SaveState = "saved" | "dirty" | "saving" | "failed";

/** The body as printed: React elements from the model, never HTML. */
function PrintSheet({ body, lang }: { body: Body; lang: Lang }) {
  return (
    <div className="draft-text" dir={lang === "ar" ? "rtl" : "ltr"} lang={lang}>
      {body.blocks.map((b, i) => {
        const Tag = b.k === "h1" ? "h2" : b.k === "h2" ? "h3" : "p";
        const align = b.a === "start" ? undefined : b.a;
        const runs = b.r.filter((r) => r.t);
        return (
          <Tag key={i} style={align ? { textAlign: align } : undefined}>
            {runs.length === 0 ? <br /> : runs.map((r, j) => {
              let node: ReactNode = r.t.split("\n").flatMap((part, k) => (k > 0 ? [<br key={`b${k}`} />, part] : [part]));
              if (r.u) node = <u>{node}</u>;
              if (r.i) node = <i>{node}</i>;
              if (r.b) node = <b>{node}</b>;
              return <span key={j}>{node}</span>;
            })}
          </Tag>
        );
      })}
    </div>
  );
}

function ToolIcon({ d }: { d: string }) {
  return <svg viewBox="0 0 24 24" className="h-[17px] w-[17px]" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round"><path d={d} /></svg>;
}

/** "Listening", or "writing… 6 s" while a sentence is being turned into text, and how
 *  long the last one took, so a slow computer shows as slow rather than stuck. */
function DictationStatus({ dict, w }: { dict: ReturnType<typeof useDictation>; w: Record<string, string> }) {
  const [, tick] = useState(0);
  useEffect(() => {
    if (dict.since === null) return;
    const t = window.setInterval(() => tick((n) => n + 1), 500);
    return () => window.clearInterval(t);
  }, [dict.since]);
  const secs = (ms: number) => (ms / 1000).toFixed(ms < 10_000 ? 1 : 0);
  return (
    <span className="me-2 text-[12.5px] font-semibold text-oxblood" role="status">
      {dict.pending > 0
        ? `${w.writing} ${dict.since ? secs(Date.now() - dict.since) + " " + w.sec : ""}${dict.pending > 1 ? ` · ${fill(w.waiting, { n: dict.pending - 1 })}` : ""}`
        : w.listening}
      {dict.last && <span className="ms-2 font-normal text-muted">{dict.last.text ? fill(w.last_took, { t: secs(dict.last.took_ms), a: secs(dict.last.audio_ms) }) : w.not_heard}</span>}
    </span>
  );
}

interface ModelStatus {
  state: "missing" | "downloading" | "ready"; supported: boolean; selected: "precise" | "fast"; downloading: "precise" | "fast" | null;
  models: { id: "precise" | "fast"; present: boolean; size_mb: number }[]; threads: number; done: number; total: number;
}

export function DraftEditor({ id, onClose }: { id: string; onClose: () => void }) {
  const { lang: uiLang, errorText } = useI18n();
  const w = words[uiLang];
  const sheet = useRef<HTMLDivElement>(null);
  const [draft, setDraft] = useState<Rec | null>(null);
  const [title, setTitle] = useState("");
  const [state, setState] = useState<SaveState>("saved");
  const [count, setCount] = useState(0);
  const [note, setNote] = useState<{ text: string; tone: "ok" | "err" } | null>(null);
  const [busy, setBusy] = useState("");
  const [printBody, setPrintBody] = useState<Body | null>(null);
  const timer = useRef<number | undefined>(undefined);
  const pending = useRef(false);
  const errorTextRef = useRef(errorText);
  errorTextRef.current = errorText;
  const lang: Lang = draft?.lang === "fr" ? "fr" : "ar";
  const rtl = lang === "ar";
  const caret = useRef<Range | null>(null);
  const [model, setModel] = useState<ModelStatus | null>(null);
  const [askModel, setAskModel] = useState(false);
  const [diag, setDiag] = useState("");
  const dict = useDictation(lang, (text) => insertDictated(text), (err) => {
    dict.stop();
    setNote({ text: errorTextRef.current(asUiError(err)), tone: "err" });
  });

  // Remembers where the cursor was in the sheet, so dictated text lands there even
  // when the lawyer has clicked a button meanwhile.
  useEffect(() => {
    const track = () => {
      const sel = window.getSelection();
      if (sel && sel.rangeCount && sheet.current?.contains(sel.anchorNode)) caret.current = sel.getRangeAt(0).cloneRange();
    };
    document.addEventListener("selectionchange", track);
    return () => document.removeEventListener("selectionchange", track);
  }, []);

  function insertDictated(text: string) {
    const root = sheet.current;
    if (!root) return;
    root.focus();
    const sel = window.getSelection();
    if (!sel) return;
    let range = caret.current && root.contains(caret.current.startContainer) ? caret.current : null;
    if (!range) { range = document.createRange(); range.selectNodeContents(root); range.collapse(false); }
    sel.removeAllRanges();
    sel.addRange(range);
    for (const part of spokenParts(text)) {
      if (part.newParagraph) { document.execCommand("insertParagraph"); continue; }
      const r = sel.getRangeAt(0);
      const node = r.startContainer;
      const before = r.collapsed && node.nodeType === Node.TEXT_NODE && r.startOffset > 0 ? (node as Text).data[r.startOffset - 1] : "";
      document.execCommand("insertText", false, (before && !/\s/.test(before) ? " " : "") + part.text);
    }
    if (sel.rangeCount) caret.current = sel.getRangeAt(0).cloneRange();
    changed();
  }

  async function refreshModel() {
    const st = await invoke<ModelStatus>("dictation_status");
    setModel(st);
    return st;
  }

  async function toggleDictation() {
    if (dict.state === "listening" || dict.state === "starting") { dict.stop(); return; }
    try {
      const st = await refreshModel();
      if (!st.supported) { setNote({ text: errorTextRef.current({ code: "dictation_cpu", detail: null }), tone: "err" }); return; }
      if (st.state !== "ready") { setAskModel(true); return; }
      void invoke("dictation_prepare").catch((err) => setNote({ text: errorTextRef.current(asUiError(err)), tone: "err" }));
      await dict.start();
    } catch (err) { setNote({ text: errorTextRef.current(asUiError(err)), tone: "err" }); }
  }

  /** Downloads a model (or simply switches to it when already here), then listens. */
  async function chooseModel(id: "precise" | "fast") {
    dict.stop();
    const present = model?.models.find((m) => m.id === id)?.present;
    const off = present ? () => {} : await listen<[number, number]>("dictation-progress", (e) => setModel((m) => m && { ...m, state: "downloading", downloading: id, done: e.payload[0], total: e.payload[1] }));
    try {
      if (present) await invoke("dictation_select", { id });
      else {
        setModel((m) => m && { ...m, state: "downloading", downloading: id, done: 0, total: 0 });
        await invoke("dictation_download", { id });
      }
      setAskModel(false);
      await refreshModel();
      void invoke("dictation_prepare").catch(() => {});
      await dict.start();
    } catch (err) {
      await refreshModel().catch(() => {});
      setNote({ text: errorTextRef.current(asUiError(err)), tone: "err" });
    } finally { off(); }
  }

  const scan = useScanFlow((pages) => {
    const paras = pages.flat().filter((p) => p.trim());
    if (!paras.length) throw { code: "ocr_empty", detail: null };
    const root = sheet.current;
    if (!root) return;
    root.focus();
    const sel = window.getSelection();
    let range = caret.current && root.contains(caret.current.startContainer) ? caret.current : null;
    if (!range) { range = document.createRange(); range.selectNodeContents(root); range.collapse(false); }
    sel?.removeAllRanges();
    sel?.addRange(range);
    paras.forEach((p, i) => { if (i > 0) document.execCommand("insertParagraph"); document.execCommand("insertText", false, p); });
    changed();
    setNote({ text: w.scan_check, tone: "ok" });
  });

  const slow = !!dict.last && dict.last.text !== "" && dict.last.took_ms > dict.last.audio_ms * 1.6 && model?.selected === "precise";

  useEffect(() => {
    records.get("draft", id).then((d) => {
      if (!d) return onClose();
      setDraft(d);
      setTitle(String(d.title ?? ""));
      const body = parseBody(d.body);
      setCount(wordCount(body));
      requestAnimationFrame(() => { if (sheet.current) renderInto(sheet.current, body); });
    }).catch(() => onClose());
  }, [id, onClose]);

  useEffect(() => { try { document.execCommand("defaultParagraphSeparator", false, "p"); } catch { /* old engine */ } }, []);

  const saveNow = useCallback(async (): Promise<boolean> => {
    window.clearTimeout(timer.current);
    if (!pending.current || !sheet.current) return true;
    pending.current = false;
    const body = readFrom(sheet.current);
    setState("saving");
    try {
      await records.update("draft", id, { body: JSON.stringify(body) });
      setState(pending.current ? "dirty" : "saved");
      return true;
    } catch (err) {
      pending.current = true;
      setState("failed");
      setNote({ text: errorTextRef.current(asUiError(err)), tone: "err" });
      return false;
    }
  }, [id]);

  // Save what is left when the editor closes.
  useEffect(() => () => { void saveNow(); }, [saveNow]);

  function changed() {
    pending.current = true;
    setState("dirty");
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      if (sheet.current) setCount(wordCount(readFrom(sheet.current)));
      void saveNow();
    }, 1200);
  }

  const cmd = (name: string, value?: string) => {
    sheet.current?.focus();
    document.execCommand(name, false, value);
    changed();
  };
  const align = (a: "start" | "center" | "end" | "justify") =>
    cmd(a === "center" ? "justifyCenter" : a === "justify" ? "justifyFull" : (a === "start") === rtl ? "justifyRight" : "justifyLeft");

  function nextBlank() {
    const root = sheet.current;
    if (!root) return;
    const sel = window.getSelection();
    const after = sel && sel.rangeCount && root.contains(sel.anchorNode) ? sel.getRangeAt(0) : null;
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    const found: { node: Text; at: number }[] = [];
    for (let n = walker.nextNode() as Text | null; n; n = walker.nextNode() as Text | null) {
      let at = n.data.indexOf(BLANK);
      while (at >= 0) { found.push({ node: n, at }); at = n.data.indexOf(BLANK, at + 1); }
    }
    if (found.length === 0) { setNote({ text: w.no_blank, tone: "ok" }); return; }
    const next = found.find(({ node, at }) => {
      if (!after) return true;
      const r = document.createRange();
      r.setStart(node, at);
      return r.compareBoundaryPoints(Range.START_TO_END, after) > 0;
    }) ?? found[0];
    const range = document.createRange();
    range.setStart(next.node, next.at);
    range.setEnd(next.node, next.at + BLANK.length);
    root.focus();
    sel?.removeAllRanges();
    sel?.addRange(range);
    next.node.parentElement?.scrollIntoView({ block: "center", behavior: "smooth" });
  }

  async function saveTitle() {
    const t = title.trim();
    if (!draft || !t || t === draft.title) return;
    try { setDraft(await records.update("draft", id, { title: t })); }
    catch (err) { setNote({ text: errorText(asUiError(err)), tone: "err" }); }
  }

  async function setStatus(status: string) {
    try { setDraft(await records.update("draft", id, { status })); }
    catch (err) { setNote({ text: errorText(asUiError(err)), tone: "err" }); }
  }

  /** Renders the sheet for printing, then asks the app to print it to PDF. */
  async function printPdf(dest: string | null, file: boolean) {
    if (!sheet.current) return null;
    setPrintBody(readFrom(sheet.current));
    document.documentElement.classList.add("printing-draft");
    try {
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      await document.fonts.ready;
      return await invoke<Rec | null>("draft_export", { id, format: "pdf", dest, file });
    } catch (err) {
      if (asUiError(err).code === "pdf_unsupported") { window.print(); return null; }
      throw err;
    } finally {
      document.documentElement.classList.remove("printing-draft");
      setPrintBody(null);
    }
  }

  async function exportAs(format: "pdf" | "docx") {
    if (!(await saveNow())) return;
    const name = `${(title.trim() || "draft").replace(/[\\/:*?"<>|]/g, "")}.${format}`;
    const dest = await save({ defaultPath: name, filters: [{ name: format === "pdf" ? "PDF" : "Word", extensions: [format] }] });
    if (!dest) return;
    setBusy(format); setNote(null);
    try {
      if (format === "pdf") await printPdf(dest, false);
      else await invoke("draft_export", { id, format, dest, file: false });
      setNote({ text: w.exported, tone: "ok" });
    } catch (err) { setNote({ text: errorText(asUiError(err)), tone: "err" }); }
    finally { setBusy(""); }
  }

  async function fileInMatter() {
    if (!draft?.matter_id) { setNote({ text: w.need_matter, tone: "err" }); return; }
    if (!(await saveNow())) return;
    setBusy("file"); setNote(null);
    try {
      await printPdf(null, true);
      setDraft(await records.get("draft", id));
      setNote({ text: w.filed, tone: "ok" });
    } catch (err) { setNote({ text: errorText(asUiError(err)), tone: "err" }); }
    finally { setBusy(""); }
  }

  async function remove() {
    if (!window.confirm(w.confirm_delete)) return;
    window.clearTimeout(timer.current);
    pending.current = false;
    try { await records.remove("draft", id); onClose(); }
    catch (err) { setNote({ text: errorText(asUiError(err)), tone: "err" }); }
  }

  const stateText = { saved: w.saved, dirty: w.unsaved, saving: w.saving, failed: w.save_failed }[state];
  const tools = useMemo(() => [
    { key: "bold", label: w.bold, el: <b className="font-serif text-[16px]">{uiLang === "ar" ? "غ" : "G"}</b>, run: () => cmd("bold") },
    { key: "italic", label: w.italic, el: <i className="font-serif text-[16px]">{uiLang === "ar" ? "م" : "I"}</i>, run: () => cmd("italic") },
    { key: "underline", label: w.underline, el: <u className="font-serif text-[16px]">{uiLang === "ar" ? "س" : "S"}</u>, run: () => cmd("underline") },
    null,
    { key: "h1", label: w.h1, el: <span>{w.h1}</span>, run: () => cmd("formatBlock", "h2") },
    { key: "h2", label: w.h2, el: <span>{w.h2}</span>, run: () => cmd("formatBlock", "h3") },
    { key: "p", label: w.p, el: <span>{w.p}</span>, run: () => cmd("formatBlock", "p") },
    null,
    { key: "start", label: rtl ? w.start : w.end, el: <ToolIcon d={rtl ? "M20 6H4M20 10h-10M20 14H4M20 18h-10" : "M4 6h16M4 10h10M4 14h16M4 18h10"} />, run: () => align("start") },
    { key: "center", label: w.center, el: <ToolIcon d="M4 6h16M7 10h10M4 14h16M7 18h10" />, run: () => align("center") },
    { key: "end", label: rtl ? w.end : w.start, el: <ToolIcon d={rtl ? "M4 6h16M4 10h10M4 14h16M4 18h10" : "M20 6H4M20 10h-10M20 14H4M20 18h-10"} />, run: () => align("end") },
    { key: "justify", label: w.justify, el: <ToolIcon d="M4 6h16M4 10h16M4 14h16M4 18h16" />, run: () => align("justify") },
    null,
    { key: "undo", label: w.undo, el: <ToolIcon d={uiLang === "ar" ? "M15 7l4 4-4 4M19 11H9a5 5 0 0 0 0 10h2" : "M9 7l-4 4 4 4M5 11h10a5 5 0 0 1 0 10h-2"} />, run: () => cmd("undo") },
    { key: "redo", label: w.redo, el: <ToolIcon d={uiLang === "ar" ? "M9 7l-4 4 4 4M5 11h10a5 5 0 0 1 0 10h-2" : "M15 7l4 4-4 4M19 11H9a5 5 0 0 0 0 10h2"} />, run: () => cmd("redo") },
  // eslint-disable-next-line react-hooks/exhaustive-deps
  ], [uiLang, rtl]);

  return (
    <div className="flex min-h-full flex-col">
      <header className="sticky top-0 z-10 border-b border-line bg-paper/95 backdrop-blur">
        <div className="flex flex-wrap items-center gap-3 px-6 pt-4 pb-3">
          <button type="button" className="btn-ghost h-9 px-2.5" onClick={() => { void saveNow().then(onClose); }}>{uiLang === "ar" ? "→" : "←"} {w.back}</button>
          <input aria-label={w.doc_title} className="display min-w-48 flex-1 bg-transparent text-[24px] text-navy outline-none focus:underline focus:decoration-brass/40 focus:underline-offset-8"
            value={title} onChange={(e) => setTitle(e.target.value)} onBlur={saveTitle} onKeyDown={(e) => { if (e.key === "Enter") (e.target as HTMLInputElement).blur(); }} maxLength={200} />
          <span className={`text-[12.5px] font-semibold ${state === "failed" ? "text-oxblood" : state === "saved" ? "text-olive" : "text-muted"}`} role="status">{stateText}</span>
          <select className="field h-9 w-auto py-0 text-[13.5px]" value={String(draft?.status ?? "draft")} onChange={(e) => setStatus(e.target.value)} aria-label="status">
            <option value="draft">{w.draft}</option>
            <option value="final">{w.final}</option>
          </select>
          <button type="button" className="btn-outline" onClick={() => exportAs("docx")} disabled={!!busy}>{busy === "docx" ? w.exporting : w.word}</button>
          <button type="button" className="btn-outline" onClick={() => exportAs("pdf")} disabled={!!busy}>{busy === "pdf" ? w.exporting : w.pdf}</button>
          <button type="button" className="btn-primary" onClick={fileInMatter} disabled={!!busy || !draft?.matter_id} title={draft?.matter_id ? "" : w.need_matter}>{busy === "file" ? w.exporting : w.file}</button>
        </div>
        <div className="flex flex-wrap items-center gap-0.5 px-5 pb-2" role="toolbar">
          <button type="button" onMouseDown={(e) => { e.preventDefault(); void toggleDictation(); }} aria-pressed={dict.state === "listening"}
            className={`me-2 inline-flex h-8 items-center gap-2 rounded-full border px-3 text-[13.5px] font-semibold transition-colors ${dict.state === "listening" ? "border-oxblood bg-oxblood text-white" : "border-line-strong bg-white text-navy hover:border-navy/40"}`}>
            <span className="relative grid h-4 w-4 place-items-center">
              {dict.state === "listening" && <span className="absolute inset-0 rounded-full bg-white/40" style={{ transform: `scale(${1 + dict.level * 1.6})`, transition: "transform 90ms linear" }} />}
              <svg viewBox="0 0 24 24" className="relative h-4 w-4" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round"><rect x="9" y="3" width="6" height="11" rx="3" /><path d="M5 11a7 7 0 0 0 14 0M12 18v3" /></svg>
            </span>
            {dict.state === "listening" ? w.stop_dictate : w.dictate}
          </button>
          {(dict.state === "listening" || dict.pending > 0) && <DictationStatus dict={dict} w={w} />}
          {tools.map((t, i) => t === null
            ? <span key={`s${i}`} className="mx-1.5 h-5 w-px bg-line-strong" />
            : <button key={t.key} type="button" className="draft-tool" title={t.label} aria-label={t.label} onMouseDown={(e) => { e.preventDefault(); t.run(); }}>{t.el}</button>)}
          <span className="mx-1.5 h-5 w-px bg-line-strong" />
          <button type="button" className="draft-tool gap-1.5 !flex" onMouseDown={(e) => { e.preventDefault(); void scan.start(); }}>
            <svg viewBox="0 0 24 24" className="h-4 w-4" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round"><path d="M4 8V6a2 2 0 0 1 2-2h2M16 4h2a2 2 0 0 1 2 2v2M20 16v2a2 2 0 0 1-2 2h-2M8 20H6a2 2 0 0 1-2-2v-2M7 12h10" /></svg>{w.insert_scan}
          </button>
          <ScanDialog flow={scan} w={w} />
          <span className="mx-1.5 h-5 w-px bg-line-strong" />
          <button type="button" className="draft-tool gap-1.5 !flex text-brass-2 !text-[#7d6131]" onMouseDown={(e) => { e.preventDefault(); nextBlank(); }}>
            <span className="font-serif text-[15px] leading-none">……</span>{w.next_blank}
          </button>
          <span className="ms-auto text-[12.5px] text-muted">
            {draft?.matter_title ? fill(w.filed_in, { m: String(draft.matter_title) }) + " · " : ""}{fill(w.words, { n: count })}
          </span>
        </div>
      {slow && !askModel && (
        <p className="mx-6 mb-3 mt-1 flex flex-wrap items-center gap-3 rounded-md bg-[#fbf6ea] px-3 py-2 text-[13.5px] text-ink-soft">
          {w.slow_hint}
          <button type="button" className="font-semibold text-navy underline decoration-brass/60 underline-offset-4" onClick={() => { setAskModel(true); void refreshModel(); }}>{w.try_fast}</button>
        </p>
      )}
      {askModel && model && (
        <div className="mx-6 mb-3 mt-1 max-h-[60vh] overflow-y-auto rounded-lg border border-brass/40 bg-[#fbf6ea] px-5 py-4">
          <div className="flex items-start gap-4">
            <div className="min-w-0 flex-1">
              <b className="display block text-[18px] text-navy">{w.model_title}</b>
              <p className="mt-1 max-w-3xl text-[13.5px] leading-relaxed text-ink-soft">{w.model_text}</p>
            </div>
            <button type="button" className="btn-ghost h-8 px-2" onClick={() => setAskModel(false)}>{w.later}</button>
          </div>
          <div className="mt-3 grid gap-2.5 md:grid-cols-2">
            {model.models.map((m) => {
              const busy = model.state === "downloading" && model.downloading === m.id;
              const current = m.present && model.selected === m.id;
              return (
                <div key={m.id} className={`rounded-md border bg-white px-4 py-3 ${current ? "border-navy" : "border-line"}`}>
                  <div className="flex items-baseline justify-between gap-3">
                    <b className="text-[15px] text-navy">{m.id === "precise" ? w.precise : w.fast}{(m.id === "fast") === (model.threads <= 4) && <span className="ms-2 text-[12px] font-semibold text-olive">{w.recommended}</span>}</b>
                    <small className="text-[12.5px] text-muted">{m.size_mb} {w.mb}</small>
                  </div>
                  <p className="mt-0.5 text-[13px] leading-relaxed text-muted">{m.id === "precise" ? w.precise_about : w.fast_about}</p>
                  {busy ? (
                    <div className="mt-2.5">
                      <div className="h-1.5 overflow-hidden rounded-full bg-line"><div className="h-full bg-brass transition-[width]" style={{ width: `${model.total ? Math.round((model.done / model.total) * 100) : 2}%` }} /></div>
                      <div className="mt-1.5 flex items-center justify-between text-[12.5px] text-muted">
                        <span>{fill(w.model_progress, { d: Math.round(model.done / 1048576), t: Math.round(model.total / 1048576) || "…" })}</span>
                        <button type="button" className="font-semibold text-oxblood" onClick={() => void invoke("dictation_cancel")}>{w.stop_download}</button>
                      </div>
                    </div>
                  ) : (
                    <button type="button" className={`mt-2.5 ${current ? "btn-outline" : "btn-primary"} h-8 text-[13px]`} disabled={model.state === "downloading" || current} onClick={() => void chooseModel(m.id)}>
                      {current ? w.in_use : m.present ? w.use_this : w.model_get}
                    </button>
                  )}
                </div>
              );
            })}
          </div>
          <div className="mt-3">
            <button type="button" className="text-[12.5px] font-semibold text-muted underline underline-offset-4" onClick={() => void invoke<string>("dictation_log").then(setDiag)}>{w.diagnose}</button>
            {diag && <pre dir="ltr" className="mt-2 max-h-48 overflow-auto rounded border border-line bg-white p-2 text-start text-[11.5px] leading-snug text-ink-soft">{diag}</pre>}
          </div>
        </div>
      )}
      {note && <p className={`mx-6 mb-3 mt-1 rounded-md px-3 py-2 text-[13.5px] ${note.tone === "err" ? "bg-oxblood/10 text-oxblood" : "bg-olive-soft text-olive"}`} role="alert">{note.text}</p>}
      </header>
      <div className="flex-1 px-6 py-8">
        <div ref={sheet} className="draft-sheet draft-text" contentEditable suppressContentEditableWarning spellCheck
          dir={rtl ? "rtl" : "ltr"} lang={lang} aria-label={title}
          onInput={changed} onBlur={() => { void saveNow(); }}
          onPaste={(e) => { e.preventDefault(); document.execCommand("insertText", false, e.clipboardData.getData("text/plain")); }}
          onDrop={(e) => e.preventDefault()}
          onKeyDown={(e) => {
            const mod = e.ctrlKey || e.metaKey;
            if (mod && e.key.toLowerCase() === "s") { e.preventDefault(); void saveNow(); }
          }} />
        <p className="mx-auto mt-4 max-w-[820px] text-center text-[12.5px] text-muted">{w.hint} {w.dictate_tip}</p>
        <div className="mx-auto mt-6 max-w-[820px] text-center">
          <button type="button" className="text-[13px] font-semibold text-oxblood/80 hover:text-oxblood" onClick={remove}>{w.delete}</button>
        </div>
      </div>
      {printBody && createPortal(<PrintSheet body={printBody} lang={lang} />, document.getElementById("print-root") ?? document.body)}
    </div>
  );
}
