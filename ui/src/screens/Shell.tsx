import { useCallback, useEffect, useState, type FormEvent, type ReactNode } from "react";
import { api, asUiError, type FirmProfile, type LicenseStatus, type UiError, type VerifyReport } from "../api";
import { useI18n } from "../App";
import { fmt, type Strings } from "../i18n";
import { ActivityLog } from "./Activity";
import { BackupBanner, BackupCard, useAutoBackup, useBackupSettings } from "./Backup";
import { Calendar } from "./Calendar";
import { Conflicts } from "./Conflicts";
import { DocumentsPage } from "./Documents";
import { DraftEditor, DraftNav, DraftsPage } from "./Drafts";
import { FinancePage } from "./Money";
import { OfficeCard, SyncIndicator, useBackgroundSync, useOfficeStatus, type OfficeStatus } from "./Office";
import { AllTasks, Clients, Matters, PageHeader } from "./Records";
import { Dashboard } from "./Dashboard";

type Page = "dashboard" | "clients" | "matters" | "calendar" | "drafts" | "documents" | "finance" | "conflicts" | "tasks" | "activity" | "settings";

const icons: Record<string, ReactNode> = {
  dashboard: <path d="M3 12l9-8 9 8M5 10v10h14V10" />,
  clients: <><circle cx="9" cy="8" r="3.5" /><path d="M2.5 20c.8-3.5 3.4-5.5 6.5-5.5s5.7 2 6.5 5.5M16 4.5a3.5 3.5 0 0 1 0 7M18 14.5c2 .6 3.2 2.5 3.5 5.5" /></>,
  matters: <><path d="M3 7h6l2 2h10v11H3z" /><path d="M3 7V4h7l2 2" /></>,
  calendar: <><rect x="3" y="5" width="18" height="16" rx="2" /><path d="M3 10h18M8 3v4M16 3v4" /></>,
  conflicts: <><path d="M12 3l9 16H3z" /><path d="M12 10v4M12 17v.5" /></>,
  drafts: <><path d="M4 20h4L19 9l-4-4L4 16z" /><path d="M13.5 6.5l4 4M14 20h6" /></>,
  documents: <><path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z" /><path d="M14 3v5h5" /></>,
  tasks: <><path d="M9 6h11M9 12h11M9 18h11" /><path d="M4 6l1 1 2-2M4 12l1 1 2-2M4 18l1 1 2-2" /></>,
  activity: <><path d="M12 8v4l3 2" /><circle cx="12" cy="12" r="9" /></>,
  finance: <><path d="M12 3v18M17 7.5C17 5.6 14.8 4.5 12 4.5S7 5.6 7 7.5 9.2 10.3 12 11s5 1.9 5 4-2.2 3.5-5 3.5-5-1.1-5-3" /></>,
  billing: <><rect x="3" y="6" width="18" height="13" rx="2" /><path d="M3 10h18M7 15h4" /></>,
  settings: <><circle cx="12" cy="12" r="3" /><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z" /></>,
  lock: <><rect x="4" y="11" width="16" height="10" rx="2" /><path d="M8 11V7a4 4 0 0 1 8 0v4" /></>,
};

function Icon({ name, className = "h-[18px] w-[18px]" }: { name: string; className?: string }) {
  return <svg viewBox="0 0 24 24" className={className} fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">{icons[name]}</svg>;
}

export function Shell({ onLock }: { onLock: () => void }) {
  const { t, lang, toggleLang } = useI18n();
  const [page, setPage] = useState<Page>("dashboard");
  const [matterId, setMatterId] = useState<string | null>(null);
  const [userName, setUserName] = useState("");
  const [firm, setFirm] = useState<FirmProfile>({ name: "", logo: null });
  useEffect(() => { api.firmProfile().then(setFirm).catch(() => {}); }, []);
  const [license, setLicense] = useState<LicenseStatus | null>(null);
  useEffect(() => { api.licenseStatus().then(setLicense).catch(() => {}); }, [page]);
  const [backup, reloadBackup] = useBackupSettings();
  useEffect(reloadBackup, [page, reloadBackup]);
  useAutoBackup(reloadBackup);
  const [office, reloadOffice] = useOfficeStatus();
  const [reachable, setReachable] = useState(true);
  useBackgroundSync((ok) => { setReachable(ok); reloadOffice(); });
  useEffect(reloadOffice, [page, reloadOffice]);
  useEffect(() => { api.status().then((s) => setUserName(s.user_name ?? "")); }, []);
  const [draftId, setDraftId] = useState<string | null>(null);
  const go = (p: Page) => { setPage(p); setMatterId(null); setDraftId(null); };
  const openMatter = (id: string) => { setPage("matters"); setMatterId(id); setDraftId(null); };
  const closeDraft = useCallback(() => setDraftId(null), []);

  const navItem = (key: string, label: string, opts: { active?: boolean; onClick?: () => void }) => (
    <button key={key} type="button" onClick={opts.onClick} aria-current={opts.active ? "page" : undefined}
      className={`group relative flex w-full items-center gap-3 rounded-xl px-3 py-[9px] text-start text-[14.5px] transition-all
        ${opts.active ? "nav-active font-semibold text-white" : "text-[#aeb8c6] hover:bg-white/[0.05] hover:text-white"}`}>
      {opts.active && <span className="absolute inset-y-2 start-0 w-[3px] rounded-full bg-gradient-to-b from-brass-2 to-brass" />}
      <span className={`grid h-7 w-7 place-items-center rounded-lg transition-colors ${opts.active ? "bg-brass/20 text-brass-2" : "text-[#7e8a9b] group-hover:text-brass-2"}`}><Icon name={key} className="h-[17px] w-[17px]" /></span>
      <span className="flex-1">{label}</span>
    </button>
  );
  const group = (title: string) => <p className="mt-6 mb-2 flex items-center gap-2 px-3 text-[11px] font-semibold tracking-[0.12em] text-brass-2/70"><span className="h-px w-3 bg-brass-2/40" />{title}</p>;
  const initials = userName.replace(/^ذ\.\s*/, "").split(/\s+/).map((w) => w[0]).slice(0, 2).join("");

  return (
    <div className="grid h-full grid-cols-[248px_1fr]">
      <aside className="sidebar relative flex h-full flex-col overflow-hidden px-3 pt-6 pb-4 text-[#b9c1cc]">
        <div className="relative flex items-center gap-3 rounded-2xl border border-white/[0.06] bg-white/[0.03] px-3 py-3 text-white">
          <span className="grid h-11 w-11 flex-none place-items-center rounded-xl border border-brass/40 bg-gradient-to-b from-[#1c3656] to-[#0f2238] shadow-[0_4px_14px_-6px_rgba(0,0,0,.6)]">
            <img src={firm.logo ?? "/mizan-mark.svg"} alt="" className="h-8 w-8 rounded-md object-contain" />
          </span>
          <div className="min-w-0">
            <b className="display line-clamp-2 block text-[17px] leading-snug" title={firm.name}>{firm.name || t.app_name}</b>
            <small className="text-[12px] tracking-[0.04em] text-brass-2">{firm.name ? t.app_name : t.app_sub}</small>
          </div>
        </div>
        <nav className="relative mt-2 flex flex-col gap-0.5">
          {group(sideWords[lang].work)}
          {navItem("dashboard", t.nav_dashboard, { active: page === "dashboard", onClick: () => go("dashboard") })}
          {navItem("clients", t.nav_clients, { active: page === "clients", onClick: () => go("clients") })}
          {navItem("matters", t.nav_matters, { active: page === "matters", onClick: () => go("matters") })}
          {navItem("calendar", t.nav_calendar, { active: page === "calendar", onClick: () => go("calendar") })}
          {navItem("drafts", t.nav_drafts, { active: page === "drafts", onClick: () => go("drafts") })}
          {navItem("documents", t.nav_documents, { active: page === "documents", onClick: () => go("documents") })}
          {navItem("tasks", t.nav_tasks, { active: page === "tasks", onClick: () => go("tasks") })}
          {navItem("conflicts", t.nav_conflicts, { active: page === "conflicts", onClick: () => go("conflicts") })}
          {group(sideWords[lang].office)}
          {navItem("finance", t.nav_finance, { active: page === "finance", onClick: () => go("finance") })}
          {navItem("activity", t.audit_title, { active: page === "activity", onClick: () => go("activity") })}
          {navItem("settings", t.nav_settings, { active: page === "settings", onClick: () => go("settings") })}
        </nav>
        <div className="relative mt-auto rounded-2xl border border-white/[0.06] bg-white/[0.03] p-2 pt-3">
          {userName && (
            <div className="mb-2 flex items-center gap-3 px-3">
              <span className="grid h-9 w-9 flex-none place-items-center rounded-full bg-gradient-to-b from-brass-2 to-brass text-[13px] font-bold text-navy shadow-[0_0_0_3px_rgba(216,187,121,.15)]">{initials}</span>
              <span className="min-w-0"><b className="block truncate text-[14px] font-semibold text-white">{userName}</b><small className="text-[11.5px] text-[#7f8a97]">{t.signed_in_as}</small></span>
            </div>
          )}
          <SyncIndicator status={office} reachable={reachable} onOpen={() => go("settings")} />
          <div className="mt-1 flex items-center gap-1 px-1">
            <button type="button" onClick={onLock} className="btn h-8 flex-1 justify-start px-2 text-[13px] font-medium text-[#b9c1cc] hover:bg-white/[0.04] hover:text-white">
              <Icon name="lock" className="h-4 w-4" />{t.lock}
            </button>
            <button type="button" onClick={toggleLang} className="btn h-8 px-2 text-[13px] font-medium text-[#b9c1cc] hover:bg-white/[0.04] hover:text-white">{t.lang_switch}</button>
          </div>
        </div>
      </aside>
      <main className="min-w-0 overflow-y-auto">
        <DraftNav.Provider value={setDraftId}>
        {draftId ? <DraftEditor key={draftId} id={draftId} onClose={closeDraft} /> : <>
        {license && <LicenseBanner status={license} onOpen={() => go("settings")} />}
        <BackupBanner settings={backup} onOpen={() => go("settings")} />
        {page === "dashboard" && <Dashboard go={go} openMatter={openMatter} userName={userName} />}
        {page === "clients" && <Clients openMatter={openMatter} />}
        {page === "matters" && <Matters openId={matterId} onOpen={setMatterId} />}
        {page === "calendar" && <Calendar openMatter={openMatter} />}
        {page === "documents" && <DocumentsPage openMatter={openMatter} />}
        {page === "conflicts" && <Conflicts />}
        {page === "tasks" && <AllTasks />}
        {page === "activity" && <ActivityLog />}
        {page === "settings" && <Settings firm={firm} onFirmChange={setFirm} license={license} onLicense={setLicense} onBackupChange={reloadBackup} office={office} reloadOffice={reloadOffice} />}
        {page === "drafts" && <DraftsPage />}
        {page === "finance" && <FinancePage openMatter={openMatter} />}
        </>}
        </DraftNav.Provider>
      </main>
    </div>
  );
}

const sideWords: Record<"ar" | "fr", { work: string; office: string }> = {
  ar: { work: "العمل اليومي", office: "المكتب" },
  fr: { work: "Au quotidien", office: "Le cabinet" },
};

/** Shrinks an image file to at most 256 px and returns it as a PNG data URL. */
function shrinkImage(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => {
      const scale = Math.min(1, 256 / Math.max(img.width, img.height));
      const canvas = document.createElement("canvas");
      canvas.width = Math.round(img.width * scale);
      canvas.height = Math.round(img.height * scale);
      canvas.getContext("2d")!.drawImage(img, 0, 0, canvas.width, canvas.height);
      URL.revokeObjectURL(img.src);
      resolve(canvas.toDataURL("image/png"));
    };
    img.onerror = reject;
    img.src = URL.createObjectURL(file);
  });
}

export function licenseText(t: Strings, s: LicenseStatus): string {
  switch (s.state) {
    case "trial": return fmt(t.lic_trial, { d: s.days_left });
    case "active": return fmt(t.lic_active, { d: s.days_left, date: `\u2066${s.license.expires}\u2069` }); // keep the date left-to-right inside Arabic text
    case "grace": return fmt(t.lic_grace, { d: s.days_left });
    case "expired": return t.lic_expired;
    case "clock_problem": return t.lic_clock;
  }
}

/** Shown on every page during the trial's last week, the grace period and read-only. */
function LicenseBanner({ status, onOpen }: { status: LicenseStatus; onOpen: () => void }) {
  const { t } = useI18n();
  const urgent = status.state === "expired" || status.state === "clock_problem";
  const show = urgent || status.state === "grace" || (status.state === "trial" && status.days_left <= 7);
  if (!show) return null;
  return (
    <div role="status" className={`notice ${urgent ? "border-oxblood/20 bg-oxblood-soft text-oxblood" : "border-brass/30 bg-brass-soft text-brass-3"}`}>
      <svg viewBox="0 0 24 24" className="h-[18px] w-[18px] flex-none" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round"><path d="M12 3l9 16H3z" /><path d="M12 10v4M12 17v.5" /></svg>
      <span className="flex-1">{licenseText(t, status)}</span>
      <button type="button" className="btn-outline h-8 text-sm" onClick={onOpen}>{t.lic_renew}</button>
    </div>
  );
}

function LicenseCard({ status, onChange }: { status: LicenseStatus | null; onChange: (s: LicenseStatus) => void }) {
  const { t, errorText } = useI18n();
  const [text, setText] = useState("");
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const lic = status && "license" in status ? status.license : null;

  const describe = (e: UiError) => {
    const code = e.code === "validation" ? e.detail?.split(":")[1] : undefined;
    const s = code ? (t[`err_${code}` as keyof Strings] as string | undefined) : undefined;
    return s ?? errorText(e);
  };

  async function activate(e: FormEvent) {
    e.preventDefault();
    setBusy(true); setMsg(null);
    try { const s = await api.activateLicense(text.trim()); onChange(s); setText(""); setMsg({ ok: true, text: licenseText(t, s) }); }
    catch (err) { setMsg({ ok: false, text: describe(asUiError(err)) }); }
    setBusy(false);
  }

  return (
    <section className="card lg:col-span-2">
      <h2 className="sheet-title mb-1">{t.license}</h2>
      {status && <p className={`mb-5 text-sm ${status.state === "expired" || status.state === "clock_problem" ? "text-oxblood" : "text-muted"}`}>{licenseText(t, status)}</p>}
      {lic && (
        <dl className="mb-5 grid grid-cols-3 gap-4 rounded-lg bg-paper p-4 text-sm">
          <div><dt className="text-muted">{t.lic_licensee}</dt><dd className="font-semibold">{lic.licensee}</dd></div>
          <div><dt className="text-muted">{t.lic_seats}</dt><dd className="font-semibold">{lic.seats}</dd></div>
          <div><dt className="text-muted">{t.lic_expires}</dt><dd className="font-semibold" dir="ltr">{lic.expires}</dd></div>
        </dl>
      )}
      <form onSubmit={activate}>
        <label className="label" htmlFor="lic">{t.lic_paste}</label>
        <textarea id="lic" dir="ltr" rows={3} className="field h-auto py-2 font-mono text-xs" value={text} onChange={(e) => setText(e.target.value)} spellCheck={false} />
        <p className="hint mb-4">{t.lic_paste_hint}</p>
        {msg && <p className={`mb-4 rounded-md px-3 py-2 text-sm ${msg.ok ? "bg-olive-soft text-olive" : "error"}`} role="status">{msg.text}</p>}
        <button className="btn-dark" disabled={busy || !text.trim()}>{t.lic_activate}</button>
      </form>
    </section>
  );
}

function FirmCard({ firm, onFirmChange }: { firm: FirmProfile; onFirmChange: (f: FirmProfile) => void }) {
  const { t, errorText } = useI18n();
  const [name, setName] = useState(firm.name);
  const [logo, setLogo] = useState<string | null>(firm.logo);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  useEffect(() => { setName(firm.name); setLogo(firm.logo); }, [firm]);

  async function save(e: FormEvent) {
    e.preventDefault();
    try { onFirmChange(await api.setFirmProfile(name, logo)); setMsg({ ok: true, text: t.saved }); }
    catch (err) { setMsg({ ok: false, text: errorText(asUiError(err)) }); }
  }

  return (
    <section className="card lg:col-span-2">
      <h2 className="sheet-title mb-5">{t.firm_profile}</h2>
      <form onSubmit={save} className="grid gap-6 sm:grid-cols-[1fr_auto]">
        <div>
          <label className="label" htmlFor="firm-name">{t.firm_name}</label>
          <input id="firm-name" className="field" value={name} onChange={(e) => setName(e.target.value)} maxLength={120} />
          <p className="hint mb-4">{t.firm_name_hint}</p>
          {msg && <p className={`mb-4 rounded-md px-3 py-2 text-sm ${msg.ok ? "bg-olive-soft text-olive" : "error"}`} role="status">{msg.text}</p>}
          <button className="btn-dark">{t.save}</button>
        </div>
        <div className="text-center">
          <span className="label">{t.firm_logo}</span>
          <div className="mx-auto mb-3 grid h-28 w-28 place-items-center overflow-hidden rounded-lg border border-line bg-paper">
            {logo ? <img src={logo} alt="" className="max-h-full max-w-full object-contain" /> : <img src="/mizan-mark.svg" alt="" className="h-14 w-14 opacity-40" />}
          </div>
          <label className="btn-outline h-9 cursor-pointer text-sm">
            {t.logo_choose}
            <input type="file" accept="image/png,image/jpeg,image/webp" className="sr-only"
              onChange={(e) => { const f = e.target.files?.[0]; if (f) shrinkImage(f).then(setLogo); e.target.value = ""; }} />
          </label>
          {logo && <button type="button" className="btn-ghost mt-1 block w-full text-sm text-ink-soft" onClick={() => setLogo(null)}>{t.logo_remove}</button>}
          <p className="hint">{t.logo_hint}</p>
        </div>
      </form>
    </section>
  );
}

function Settings({ firm, onFirmChange, license, onLicense, onBackupChange, office, reloadOffice }: { firm: FirmProfile; onFirmChange: (f: FirmProfile) => void; license: LicenseStatus | null; onLicense: (s: LicenseStatus) => void; onBackupChange: () => void; office: OfficeStatus | null; reloadOffice: () => void }) {
  const { t, errorText } = useI18n();
  const [current, setCurrent] = useState("");
  const [next, setNext] = useState("");
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const [report, setReport] = useState<VerifyReport | null>(null);

  async function changePassword(e: FormEvent) {
    e.preventDefault();
    setBusy(true); setMsg(null);
    try { await api.changePassword(current, next); setMsg({ ok: true, text: t.password_changed }); setCurrent(""); setNext(""); }
    catch (err) { setMsg({ ok: false, text: errorText(asUiError(err)) }); }
    setBusy(false);
  }

  return (
    <>
      <PageHeader title={t.nav_settings} />
      <div className="grid max-w-5xl gap-6 px-10 pb-12 lg:grid-cols-2">
        <OfficeCard status={office} reload={reloadOffice} />
        <BackupCard onChange={onBackupChange} />
        <LicenseCard status={license} onChange={onLicense} />
        <FirmCard firm={firm} onFirmChange={onFirmChange} />
        <section className="card">
          <h2 className="sheet-title mb-1">{t.change_password}</h2>
          <p className="mb-5 text-sm text-muted">{t.auto_lock}</p>
          <form onSubmit={changePassword}>
            <label className="label" htmlFor="cur">{t.current_password}</label>
            <input id="cur" type="password" className="field mb-4" value={current} onChange={(e) => setCurrent(e.target.value)} />
            <label className="label" htmlFor="nxt">{t.new_password}</label>
            <input id="nxt" type="password" className="field" value={next} onChange={(e) => setNext(e.target.value)} />
            <p className="hint mb-4">{t.password_hint}</p>
            {msg && <p className={`mb-4 rounded-md px-3 py-2 text-sm ${msg.ok ? "bg-olive-soft text-olive" : "error"}`} role="status">{msg.text}</p>}
            <button className="btn-dark" disabled={busy || !current || !next}>{t.save}</button>
          </form>
        </section>
        <section className="card">
          <h2 className="sheet-title mb-1">{t.audit_title}</h2>
          <p className="mb-5 text-sm text-muted">{t.audit_intro}</p>
          <button type="button" className="btn-outline" onClick={() => api.verifyAudit().then(setReport)}>{t.audit_verify}</button>
          {report && (
            <p className={`mt-4 rounded-md px-3 py-2 text-sm ${report.ok ? "bg-olive-soft text-olive" : "error"}`} role="status">
              {report.ok
                ? fmt(t.audit_ok, { events: report.events, devices: report.devices })
                : fmt(t.audit_bad, { seq: report.problem?.[1] ?? "?", reason: report.problem?.[2] ?? "" })}
            </p>
          )}
        </section>
      </div>
    </>
  );
}
