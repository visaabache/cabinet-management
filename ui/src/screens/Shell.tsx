import { useEffect, useState, type FormEvent, type ReactNode } from "react";
import { api, asUiError, type FirmProfile, type LicenseStatus, type UiError, type VerifyReport } from "../api";
import { useI18n } from "../App";
import { fmt, type Strings } from "../i18n";
import { ActivityLog } from "./Activity";
import { BackupBanner, BackupCard, useAutoBackup, useBackupSettings } from "./Backup";
import { Calendar } from "./Calendar";
import { Conflicts } from "./Conflicts";
import { OfficeCard, SyncIndicator, useBackgroundSync, useOfficeStatus, type OfficeStatus } from "./Office";
import { AllTasks, Clients, Matters, Overview } from "./Records";

type Page = "dashboard" | "clients" | "matters" | "calendar" | "conflicts" | "tasks" | "activity" | "settings";

const icons: Record<string, ReactNode> = {
  dashboard: <path d="M3 12l9-8 9 8M5 10v10h14V10" />,
  clients: <><circle cx="9" cy="8" r="3.5" /><path d="M2.5 20c.8-3.5 3.4-5.5 6.5-5.5s5.7 2 6.5 5.5M16 4.5a3.5 3.5 0 0 1 0 7M18 14.5c2 .6 3.2 2.5 3.5 5.5" /></>,
  matters: <><path d="M3 7h6l2 2h10v11H3z" /><path d="M3 7V4h7l2 2" /></>,
  calendar: <><rect x="3" y="5" width="18" height="16" rx="2" /><path d="M3 10h18M8 3v4M16 3v4" /></>,
  conflicts: <><path d="M12 3l9 16H3z" /><path d="M12 10v4M12 17v.5" /></>,
  documents: <><path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z" /><path d="M14 3v5h5" /></>,
  tasks: <><path d="M9 6h11M9 12h11M9 18h11" /><path d="M4 6l1 1 2-2M4 12l1 1 2-2M4 18l1 1 2-2" /></>,
  activity: <><path d="M12 8v4l3 2" /><circle cx="12" cy="12" r="9" /></>,
  billing: <><rect x="3" y="6" width="18" height="13" rx="2" /><path d="M3 10h18M7 15h4" /></>,
  settings: <><circle cx="12" cy="12" r="3" /><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z" /></>,
  lock: <><rect x="4" y="11" width="16" height="10" rx="2" /><path d="M8 11V7a4 4 0 0 1 8 0v4" /></>,
};

function Icon({ name, className = "h-[18px] w-[18px]" }: { name: string; className?: string }) {
  return <svg viewBox="0 0 24 24" className={className} fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">{icons[name]}</svg>;
}

// Modules planned in PLAN.md; enabled as each milestone ships.
const upcoming: { key: string; label: keyof Strings; milestone: string }[] = [
  { key: "documents", label: "nav_documents", milestone: "M5" },
  { key: "billing", label: "nav_billing", milestone: "M3" },
];

export function Shell({ onLock }: { onLock: () => void }) {
  const { t, toggleLang } = useI18n();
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
  const go = (p: Page) => { setPage(p); setMatterId(null); };
  const openMatter = (id: string) => { setPage("matters"); setMatterId(id); };

  const navItem = (key: string, label: string, opts: { active?: boolean; disabled?: boolean; onClick?: () => void; badge?: string }) => (
    <button key={key} type="button" disabled={opts.disabled} onClick={opts.onClick}
      className={`flex w-full items-center gap-2.5 rounded-[10px] px-3 py-2.5 text-start font-medium transition
        ${opts.active ? "bg-brass/20 text-white" : "text-[#c9d2de] hover:bg-white/5 hover:text-white"}
        disabled:cursor-default disabled:opacity-55 disabled:hover:bg-transparent`}>
      <span className={opts.active ? "text-brass-2" : ""}><Icon name={key} /></span>
      <span className="flex-1">{label}</span>
      {opts.badge && <span className="rounded-md bg-white/10 px-1.5 py-0.5 text-[11px]">{opts.badge}</span>}
    </button>
  );

  return (
    <div className="grid h-full grid-cols-[250px_1fr]">
      <aside className="flex h-full flex-col bg-navy px-3.5 py-5 text-[#c9d2de]">
        <div className="flex items-center gap-2.5 px-2 pb-6 text-white">
          <img src={firm.logo ?? "/mizan-mark.svg"} alt="" className="h-10 w-10 flex-none rounded-lg bg-white/5 object-contain" />
          <div className="min-w-0"><b className="line-clamp-2 leading-tight" title={firm.name}>{firm.name || t.app_name}</b><small className="text-brass-2">{firm.name ? t.app_name : t.app_sub}</small></div>
        </div>
        <nav className="flex flex-col gap-0.5">
          {navItem("dashboard", t.nav_dashboard, { active: page === "dashboard", onClick: () => go("dashboard") })}
          {navItem("clients", t.nav_clients, { active: page === "clients", onClick: () => go("clients") })}
          {navItem("matters", t.nav_matters, { active: page === "matters", onClick: () => go("matters") })}
          {navItem("calendar", t.nav_calendar, { active: page === "calendar", onClick: () => go("calendar") })}
          {navItem("conflicts", t.nav_conflicts, { active: page === "conflicts", onClick: () => go("conflicts") })}
          {navItem("tasks", t.nav_tasks, { active: page === "tasks", onClick: () => go("tasks") })}
          {navItem("activity", t.audit_title, { active: page === "activity", onClick: () => go("activity") })}
          {upcoming.map((m) => navItem(m.key, t[m.label] as string, { disabled: true, badge: t.soon }))}
        </nav>
        <div className="mt-auto flex flex-col gap-0.5 border-t border-white/10 pt-3">
          {userName && <p className="px-3 pb-2 text-sm"><small className="block text-[#8b97a8]">{t.signed_in_as}</small><b className="text-white">{userName}</b></p>}
          <SyncIndicator status={office} reachable={reachable} onOpen={() => go("settings")} />
          {navItem("settings", t.nav_settings, { active: page === "settings", onClick: () => go("settings") })}
          {navItem("lock", t.lock, { onClick: onLock })}
          <button type="button" onClick={toggleLang} className="px-3 py-2 text-start text-sm text-[#c9d2de] hover:text-white">{t.lang_switch}</button>
        </div>
      </aside>
      <main className="min-w-0 overflow-y-auto">
        {license && <LicenseBanner status={license} onOpen={() => go("settings")} />}
        <BackupBanner settings={backup} onOpen={() => go("settings")} />
        {page === "dashboard" && <Dashboard go={go} />}
        {page === "clients" && <Clients openMatter={openMatter} />}
        {page === "matters" && <Matters openId={matterId} onOpen={setMatterId} />}
        {page === "calendar" && <Calendar openMatter={openMatter} />}
        {page === "conflicts" && <Conflicts />}
        {page === "tasks" && <AllTasks />}
        {page === "activity" && <ActivityLog />}
        {page === "settings" && <Settings firm={firm} onFirmChange={setFirm} license={license} onLicense={setLicense} onBackupChange={reloadBackup} office={office} reloadOffice={reloadOffice} />}
      </main>
    </div>
  );
}

function Header({ title, sub }: { title: string; sub?: string }) {
  return (
    <header className="sticky top-0 z-10 border-b border-line bg-paper/85 px-8 py-4 backdrop-blur">
      <h1 className="text-xl font-bold">{title}</h1>
      {sub && <p className="text-sm text-slate-500">{sub}</p>}
    </header>
  );
}

function Dashboard({ go }: { go: (p: Page) => void }) {
  const { t } = useI18n();
  return (
    <>
      <Header title={t.welcome} sub={t.welcome_intro} />
      <Overview go={go} />
      <div className="max-w-5xl px-8 pb-8">
        <div className="mb-6 flex flex-wrap gap-2">
          <span className="inline-flex items-center gap-2 rounded-full bg-green-50 px-3 py-1 text-sm font-semibold text-green-800"><span className="h-2 w-2 rounded-full bg-green-600" />{t.offline_badge}</span>
          <span className="inline-flex items-center gap-2 rounded-full bg-brass-soft px-3 py-1 text-sm font-semibold text-[#8a6a3a]"><Icon name="lock" className="h-4 w-4" />{t.encrypted_badge}</span>
        </div>
        <h2 className="mb-3 font-semibold text-slate-600">{t.module_next}</h2>
        <div className="grid grid-cols-[repeat(auto-fill,minmax(220px,1fr))] gap-4">
          {upcoming.map((m) => (
            <div key={m.key} className="card flex items-center gap-3 p-5">
              <span className="grid h-11 w-11 place-items-center rounded-xl bg-brass-soft text-brass"><Icon name={m.key} className="h-5 w-5" /></span>
              <div><b className="block">{t[m.label] as string}</b><small className="text-slate-500">{m.milestone} · {t.soon}</small></div>
            </div>
          ))}
        </div>
      </div>
    </>
  );
}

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
    <div role="status" className={`flex items-center gap-3 px-8 py-2.5 text-sm font-medium ${urgent ? "bg-red-50 text-red-800" : "bg-brass-soft text-[#7a5a2a]"}`}>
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
      <h2 className="mb-1 text-lg font-bold">{t.license}</h2>
      {status && <p className={`mb-5 text-sm ${status.state === "expired" || status.state === "clock_problem" ? "text-red-700" : "text-slate-500"}`}>{licenseText(t, status)}</p>}
      {lic && (
        <dl className="mb-5 grid grid-cols-3 gap-4 rounded-xl bg-paper p-4 text-sm">
          <div><dt className="text-slate-500">{t.lic_licensee}</dt><dd className="font-semibold">{lic.licensee}</dd></div>
          <div><dt className="text-slate-500">{t.lic_seats}</dt><dd className="font-semibold">{lic.seats}</dd></div>
          <div><dt className="text-slate-500">{t.lic_expires}</dt><dd className="font-semibold" dir="ltr">{lic.expires}</dd></div>
        </dl>
      )}
      <form onSubmit={activate}>
        <label className="label" htmlFor="lic">{t.lic_paste}</label>
        <textarea id="lic" dir="ltr" rows={3} className="field h-auto py-2 font-mono text-xs" value={text} onChange={(e) => setText(e.target.value)} spellCheck={false} />
        <p className="hint mb-4">{t.lic_paste_hint}</p>
        {msg && <p className={`mb-4 rounded-[10px] px-3 py-2 text-sm ${msg.ok ? "bg-green-50 text-green-800" : "error"}`} role="status">{msg.text}</p>}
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
      <h2 className="mb-5 text-lg font-bold">{t.firm_profile}</h2>
      <form onSubmit={save} className="grid gap-6 sm:grid-cols-[1fr_auto]">
        <div>
          <label className="label" htmlFor="firm-name">{t.firm_name}</label>
          <input id="firm-name" className="field" value={name} onChange={(e) => setName(e.target.value)} maxLength={120} />
          <p className="hint mb-4">{t.firm_name_hint}</p>
          {msg && <p className={`mb-4 rounded-[10px] px-3 py-2 text-sm ${msg.ok ? "bg-green-50 text-green-800" : "error"}`} role="status">{msg.text}</p>}
          <button className="btn-dark">{t.save}</button>
        </div>
        <div className="text-center">
          <span className="label">{t.firm_logo}</span>
          <div className="mx-auto mb-3 grid h-28 w-28 place-items-center overflow-hidden rounded-xl border border-line bg-paper">
            {logo ? <img src={logo} alt="" className="max-h-full max-w-full object-contain" /> : <img src="/mizan-mark.svg" alt="" className="h-14 w-14 opacity-40" />}
          </div>
          <label className="btn-outline h-9 cursor-pointer text-sm">
            {t.logo_choose}
            <input type="file" accept="image/png,image/jpeg,image/webp" className="sr-only"
              onChange={(e) => { const f = e.target.files?.[0]; if (f) shrinkImage(f).then(setLogo); e.target.value = ""; }} />
          </label>
          {logo && <button type="button" className="btn-ghost mt-1 block w-full text-sm text-slate-600" onClick={() => setLogo(null)}>{t.logo_remove}</button>}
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
      <Header title={t.nav_settings} />
      <div className="grid max-w-5xl gap-6 p-8 lg:grid-cols-2">
        <OfficeCard status={office} reload={reloadOffice} />
        <BackupCard onChange={onBackupChange} />
        <LicenseCard status={license} onChange={onLicense} />
        <FirmCard firm={firm} onFirmChange={onFirmChange} />
        <section className="card">
          <h2 className="mb-1 text-lg font-bold">{t.change_password}</h2>
          <p className="mb-5 text-sm text-slate-500">{t.auto_lock}</p>
          <form onSubmit={changePassword}>
            <label className="label" htmlFor="cur">{t.current_password}</label>
            <input id="cur" type="password" className="field mb-4" value={current} onChange={(e) => setCurrent(e.target.value)} />
            <label className="label" htmlFor="nxt">{t.new_password}</label>
            <input id="nxt" type="password" className="field" value={next} onChange={(e) => setNext(e.target.value)} />
            <p className="hint mb-4">{t.password_hint}</p>
            {msg && <p className={`mb-4 rounded-[10px] px-3 py-2 text-sm ${msg.ok ? "bg-green-50 text-green-800" : "error"}`} role="status">{msg.text}</p>}
            <button className="btn-dark" disabled={busy || !current || !next}>{t.save}</button>
          </form>
        </section>
        <section className="card">
          <h2 className="mb-1 text-lg font-bold">{t.audit_title}</h2>
          <p className="mb-5 text-sm text-slate-500">{t.audit_intro}</p>
          <button type="button" className="btn-outline" onClick={() => api.verifyAudit().then(setReport)}>{t.audit_verify}</button>
          {report && (
            <p className={`mt-4 rounded-[10px] px-3 py-2 text-sm ${report.ok ? "bg-green-50 text-green-800" : "error"}`} role="status">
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
