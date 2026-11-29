import { createContext, useCallback, useContext, useEffect, useState } from "react";
import { api, asUiError, type UiError } from "./api";
import { fmt, strings, type Lang, type Strings } from "./i18n";
import { RecoveryKeyStep, Recover, Setup, Unlock } from "./screens/Auth";
import { Shell } from "./screens/Shell";
import { Restore } from "./screens/Backup";

interface I18n { t: Strings; lang: Lang; toggleLang: () => void; errorText: (e: UiError) => string }
const I18nContext = createContext<I18n>(null!);
export const useI18n = () => useContext(I18nContext);

type View = { name: "loading" } | { name: "setup" } | { name: "recovery-key"; key: string }
  | { name: "unlock" } | { name: "recover" } | { name: "restore"; back: "unlock" | "setup" } | { name: "app" };

const AUTO_LOCK_MS = 15 * 60 * 1000;

function initialLang(): Lang {
  try { return localStorage.getItem("lang") === "fr" ? "fr" : "ar"; } catch { return "ar"; }
}

export default function App() {
  const [lang, setLang] = useState<Lang>(initialLang);
  const [view, setView] = useState<View>({ name: "loading" });
  const t = strings[lang];

  useEffect(() => {
    document.documentElement.lang = lang;
    document.documentElement.dir = lang === "ar" ? "rtl" : "ltr";
    try { localStorage.setItem("lang", lang); } catch { /* storage unavailable */ }
  }, [lang]);

  useEffect(() => {
    api.status()
      .then((s) => setView(s.unlocked ? { name: "app" } : s.status === "not_created" ? { name: "setup" } : { name: "unlock" }))
      .catch(() => setView({ name: "unlock" }));
  }, []);

  const lock = useCallback(() => { api.lock().finally(() => setView({ name: "unlock" })); }, []);

  // Auto-lock after inactivity while the app is open.
  useEffect(() => {
    if (view.name !== "app") return;
    let timer = window.setTimeout(lock, AUTO_LOCK_MS);
    const reset = () => { window.clearTimeout(timer); timer = window.setTimeout(lock, AUTO_LOCK_MS); };
    const events = ["mousemove", "keydown", "mousedown", "wheel", "touchstart"];
    events.forEach((e) => window.addEventListener(e, reset, { passive: true }));
    return () => { window.clearTimeout(timer); events.forEach((e) => window.removeEventListener(e, reset)); };
  }, [view.name, lock]);

  const errorText = (e: UiError) => {
    const key = `err_${e.code}` as keyof Strings;
    const s = (t[key] as string | undefined) ?? t.err_internal;
    return fmt(s, { s: e.detail ?? "" });
  };

  const i18n: I18n = { t, lang, toggleLang: () => setLang(lang === "ar" ? "fr" : "ar"), errorText };

  return (
    <I18nContext.Provider value={i18n}>
      {view.name === "loading" && <div className="grid h-full place-items-center text-slate-500">…</div>}
      {view.name === "setup" && <Setup onCreated={(key) => setView({ name: "recovery-key", key })} onRestore={() => setView({ name: "restore", back: "setup" })} />}
      {view.name === "restore" && <Restore onDone={() => setView({ name: "unlock" })} onBack={() => setView(view.back === "setup" ? { name: "setup" } : { name: "unlock" })} />}
      {view.name === "recovery-key" && <RecoveryKeyStep recoveryKey={view.key} onDone={() => setView({ name: "app" })} />}
      {view.name === "unlock" && <Unlock onUnlocked={() => setView({ name: "app" })} onForgot={() => setView({ name: "recover" })} onRestore={() => setView({ name: "restore", back: "unlock" })} />}
      {view.name === "recover" && <Recover onRecovered={() => setView({ name: "app" })} onBack={() => setView({ name: "unlock" })} />}
      {view.name === "app" && <Shell onLock={lock} />}
    </I18nContext.Provider>
  );
}

export { asUiError };
