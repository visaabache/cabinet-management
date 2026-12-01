import { useState, type FormEvent, type ReactNode } from "react";
import { api, asUiError } from "../api";
import { useI18n } from "../App";
import { restoreLabel } from "./Backup";

const MIN_PASSWORD = 10;

export function AuthLayout({ title, intro, children }: { title: string; intro: string; children: ReactNode }) {
  const { t, lang, toggleLang } = useI18n();
  return (
    <div className="grid min-h-full lg:grid-cols-[minmax(0,1fr)_minmax(380px,44%)]">
      <main className="flex min-h-full flex-col overflow-y-auto px-8 py-8 sm:px-16">
        <div className="flex justify-end">
          <button type="button" className="btn-ghost h-8 px-3 text-[13px]" onClick={toggleLang}>{t.lang_switch}</button>
        </div>
        <div className="mx-auto flex w-full max-w-[440px] flex-1 flex-col justify-center py-10">
          <div className="mb-8 flex items-center gap-3 lg:hidden">
            <img src="/mizan-mark.svg" alt="" className="h-10 w-10" />
            <b className="display text-[28px]">{t.app_name}</b>
          </div>
          <h1 className="display mb-2 text-[32px]">{title}</h1>
          <p className="mb-8 text-[15px] leading-relaxed text-muted">{intro}</p>
          {children}
        </div>
      </main>
      <aside className="hero relative hidden overflow-hidden text-white lg:flex lg:flex-col lg:justify-between lg:px-14 lg:py-12">
        {/* Hairline frame, like the border of an official document. */}
        <div className="pointer-events-none absolute inset-6 rounded-2xl border border-brass-2/25" />
        <div className="pointer-events-none absolute inset-[30px] rounded-xl border border-brass-2/10" />
        <div className="relative flex items-center gap-3">
          <span className="grid h-12 w-12 place-items-center rounded-xl border border-brass/40 bg-white/[0.04]"><img src="/mizan-mark.svg" alt="" className="h-9 w-9" /></span>
          <span className="text-[13px] tracking-[0.08em] text-brass-2">{t.app_sub}</span>
        </div>
        <div className="relative">
          <p className="display text-[88px] leading-none text-white">{lang === "ar" ? "ميزان" : "Mizan"}</p>
          <div className="my-7 flex items-center gap-2"><span className="h-px w-16 bg-gradient-to-l from-brass-2 to-transparent" /><span className="h-1.5 w-1.5 rotate-45 bg-brass-2" /><span className="h-px w-16 bg-gradient-to-r from-brass-2 to-transparent" /></div>
          <p className="display text-[26px] text-brass-2" lang="ar" dir="rtl">العدل أساس الملك</p>
        </div>
        <p className="relative max-w-sm text-[13.5px] leading-relaxed text-[#9aa5b1]">{authWords[lang].footer}</p>
      </aside>
    </div>
  );
}

const authWords = {
  ar: { footer: "ملفات مكتبكم على حاسوبكم، مشفرة، وتعمل بدون إنترنت. لا يطّلع عليها أحد غيركم." },
  fr: { footer: "Les dossiers de votre cabinet restent sur votre ordinateur, chiffrés, et fonctionnent sans Internet. Personne d'autre n'y a accès." },
};

/** Rough strength estimate, enough to nudge users toward a passphrase. */
function strength(pw: string): number {
  if (pw.length < MIN_PASSWORD) return pw.length < 6 ? 0 : 1;
  const classes = [/[a-z]/, /[A-Z]/, /\d/, /[^A-Za-z0-9]/, /[؀-ۿ]/].filter((r) => r.test(pw)).length;
  return Math.min(4, 2 + (pw.length >= 16 ? 1 : 0) + (classes >= 3 ? 1 : 0));
}

function PasswordField({ id, label, value, onChange, hint, autoFocus, showStrength }: {
  id: string; label: string; value: string; onChange: (v: string) => void; hint?: string; autoFocus?: boolean; showStrength?: boolean;
}) {
  const { t } = useI18n();
  const [visible, setVisible] = useState(false);
  const s = strength(value);
  const colors = ["bg-oxblood-soft0", "bg-orange-500", "bg-amber-400", "bg-lime-500", "bg-green-600"];
  return (
    <div className="mb-4">
      <label className="label" htmlFor={id}>{label}</label>
      <div className="relative">
        <input id={id} className="field pe-12" type={visible ? "text" : "password"} value={value}
          onChange={(e) => onChange(e.target.value)} autoFocus={autoFocus} autoComplete="off" spellCheck={false} />
        <button type="button" onClick={() => setVisible(!visible)} aria-label={visible ? "hide" : "show"}
          className="absolute inset-y-0 end-1 my-auto grid h-9 w-9 place-items-center rounded-lg text-muted hover:bg-paper">
          <svg viewBox="0 0 24 24" className="h-[18px] w-[18px]" fill="none" stroke="currentColor" strokeWidth="1.8">
            <path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12z" /><circle cx="12" cy="12" r="3" />
            {visible && <path d="M3 3l18 18" />}
          </svg>
        </button>
      </div>
      {showStrength && value && (
        <div className="mt-2 flex items-center gap-2">
          <div className="flex flex-1 gap-1">{[0, 1, 2, 3, 4].map((i) => <span key={i} className={`h-1.5 flex-1 rounded-full ${i <= s ? colors[s] : "bg-line"}`} />)}</div>
          <span className="text-xs text-muted">{t.strength[s]}</span>
        </div>
      )}
      {hint && <p className="hint">{hint}</p>}
    </div>
  );
}

export function Setup({ onCreated, onRestore }: { onCreated: (recoveryKey: string) => void; onRestore: () => void }) {
  const { t, lang, errorText } = useI18n();
  const [firm, setFirm] = useState("");
  const [owner, setOwner] = useState("");
  const [device, setDevice] = useState("");
  const [pw, setPw] = useState("");
  const [pw2, setPw2] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (!firm.trim()) return setError(`${t.firm_name}: ${t.err_validation}`);
    if (pw.length < MIN_PASSWORD) return setError(t.err_weak_password);
    if (pw !== pw2) return setError(t.passwords_differ);
    setBusy(true); setError("");
    try {
      const key = await api.createVault(pw, device, owner);
      await api.setFirmProfile(firm, null);
      onCreated(key);
    }
    catch (err) { setError(errorText(asUiError(err))); setBusy(false); }
  }

  return (
    <AuthLayout title={t.setup_title} intro={t.setup_intro}>
      <form onSubmit={submit} noValidate>
        <div className="mb-4">
          <label className="label" htmlFor="firm">{t.firm_name}</label>
          <input id="firm" className="field" value={firm} onChange={(e) => setFirm(e.target.value)} maxLength={120} autoFocus />
          <p className="hint">{t.firm_name_hint}</p>
        </div>
        <div className="mb-4 grid gap-4 sm:grid-cols-2">
          <div>
            <label className="label" htmlFor="owner">{t.owner_name}</label>
            <input id="owner" className="field" value={owner} onChange={(e) => setOwner(e.target.value)} maxLength={80} />
          </div>
          <div>
            <label className="label" htmlFor="device">{t.device_name}</label>
            <input id="device" className="field" value={device} onChange={(e) => setDevice(e.target.value)} maxLength={60} />
          </div>
          <p className="hint sm:col-span-2 -mt-2">{t.owner_name_hint} {t.device_name_hint}</p>
        </div>
        <PasswordField id="pw" label={t.password} value={pw} onChange={setPw} hint={t.password_hint} showStrength />
        <PasswordField id="pw2" label={t.password_confirm} value={pw2} onChange={setPw2} />
        {error && <p className="error mb-4" role="alert">{error}</p>}
        <button className="btn-dark w-full" disabled={busy}>{busy ? t.creating : t.create}</button>
        <button type="button" className="btn-ghost mt-2 w-full text-sm text-ink-soft" onClick={onRestore}>{restoreLabel(lang)}</button>
      </form>
    </AuthLayout>
  );
}

export function RecoveryKeyStep({ recoveryKey, onDone }: { recoveryKey: string; onDone: () => void }) {
  const { t } = useI18n();
  const [copied, setCopied] = useState(false);
  const [typed, setTyped] = useState("");
  const [saved, setSaved] = useState(false);
  const firstGroup = recoveryKey.split("-")[0];
  const typedOk = typed.trim().toUpperCase() === firstGroup;

  return (
    <AuthLayout title={t.rk_title} intro={t.rk_intro}>
      <div className="mb-3 rounded-lg border-2 border-dashed border-brass bg-brass-soft p-4 text-center font-mono text-[15px] leading-8 font-semibold tracking-wider break-all"
        dir="ltr" data-testid="recovery-key">
        {recoveryKey.split("-").map((g, i) => <span key={i} className="inline-block px-1">{g}</span>)}
      </div>
      <div className="mb-4 flex gap-2">
        <button type="button" className="btn-outline flex-1" onClick={() => navigator.clipboard?.writeText(recoveryKey).then(() => setCopied(true))}>
          {copied ? t.rk_copied : t.rk_copy}
        </button>
        <button type="button" className="btn-outline flex-1" onClick={() => window.print()}>{t.rk_print_btn}</button>
      </div>
      <p className="mb-5 text-sm text-ink-soft">{t.rk_print}</p>
      <div className="mb-4">
        <label className="label" htmlFor="rk-check">{t.rk_confirm_label}</label>
        <input id="rk-check" className="field font-mono uppercase" dir="ltr" value={typed} onChange={(e) => setTyped(e.target.value)} maxLength={8} autoComplete="off" />
        {typed.length >= 4 && !typedOk && <p className="mt-1.5 text-[13px] text-oxblood">{t.rk_confirm_wrong}</p>}
      </div>
      <label className="mb-5 flex items-center gap-2 text-sm">
        <input type="checkbox" checked={saved} onChange={(e) => setSaved(e.target.checked)} className="h-4 w-4 accent-brass" />
        {t.rk_saved}
      </label>
      <button type="button" className="btn-dark w-full" disabled={!typedOk || !saved} onClick={onDone}>{t.rk_continue}</button>
    </AuthLayout>
  );
}

export function Unlock({ onUnlocked, onForgot, onRestore }: { onUnlocked: () => void; onForgot: () => void; onRestore: () => void }) {
  const { t, lang, errorText } = useI18n();
  const [pw, setPw] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  async function submit(e: FormEvent) {
    e.preventDefault();
    setBusy(true); setError("");
    try { await api.unlock(pw); onUnlocked(); }
    catch (err) { setError(errorText(asUiError(err))); setPw(""); setBusy(false); }
  }

  return (
    <AuthLayout title={t.unlock_title} intro={t.unlock_intro}>
      <form onSubmit={submit}>
        <PasswordField id="unlock-pw" label={t.password} value={pw} onChange={setPw} autoFocus />
        {error && <p className="error mb-4" role="alert">{error}</p>}
        <button className="btn-dark w-full" disabled={busy || !pw}>{busy ? t.unlocking : t.unlock}</button>
        <button type="button" className="btn-ghost mt-2 w-full text-sm text-ink-soft" onClick={onForgot}>{t.forgot}</button>
        <button type="button" className="btn-ghost w-full text-sm text-ink-soft" onClick={onRestore}>{restoreLabel(lang)}</button>
      </form>
    </AuthLayout>
  );
}

export function Recover({ onRecovered, onBack }: { onRecovered: () => void; onBack: () => void }) {
  const { t, errorText } = useI18n();
  const [key, setKey] = useState("");
  const [pw, setPw] = useState("");
  const [pw2, setPw2] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (pw.length < MIN_PASSWORD) return setError(t.err_weak_password);
    if (pw !== pw2) return setError(t.passwords_differ);
    setBusy(true); setError("");
    try { await api.recover(key, pw); onRecovered(); }
    catch (err) { setError(errorText(asUiError(err))); setBusy(false); }
  }

  return (
    <AuthLayout title={t.recover_title} intro={t.recover_intro}>
      <form onSubmit={submit} noValidate>
        <div className="mb-4">
          <label className="label" htmlFor="rk">{t.recovery_key}</label>
          <textarea id="rk" className="field min-h-20 font-mono uppercase" dir="ltr" value={key} onChange={(e) => setKey(e.target.value)} autoFocus spellCheck={false} />
        </div>
        <PasswordField id="new-pw" label={t.new_password} value={pw} onChange={setPw} hint={t.password_hint} showStrength />
        <PasswordField id="new-pw2" label={t.password_confirm} value={pw2} onChange={setPw2} />
        {error && <p className="error mb-4" role="alert">{error}</p>}
        <button className="btn-dark w-full" disabled={busy || !key}>{busy ? t.unlocking : t.recover}</button>
        <button type="button" className="btn-ghost mt-2 w-full text-sm" onClick={onBack}>{t.back}</button>
      </form>
    </AuthLayout>
  );
}
