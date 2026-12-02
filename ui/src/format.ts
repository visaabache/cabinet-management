// Dates written the way people read them, never raw YYYY-MM-DD inside Arabic text.
import type { Lang } from "./i18n";

const locale = (lang: Lang) => (lang === "ar" ? "ar-MA" : "fr-MA");
const at = (iso: string) => new Date(`${iso}T12:00:00`);

/** "29 نونبر 2026" / "29 nov. 2026". */
export const dateText = (iso: string, lang: Lang) =>
  at(iso).toLocaleDateString(locale(lang), { day: "numeric", month: "short", year: "numeric" });

/** "الأحد 29 نونبر" — for agenda days. */
export const dayText = (iso: string, lang: Lang) =>
  at(iso).toLocaleDateString(locale(lang), { weekday: "long", day: "numeric", month: "long" });

/** Today in the Gregorian and Hijri calendars, as shown on the home page. */
export function todayBoth(lang: Lang): { gregorian: string; hijri: string } {
  const now = new Date();
  const gregorian = now.toLocaleDateString(locale(lang), { weekday: "long", day: "numeric", month: "long", year: "numeric" });
  let hijri = "";
  try {
    hijri = now.toLocaleDateString(lang === "ar" ? "ar-MA-u-ca-islamic-umalqura" : "fr-u-ca-islamic-umalqura", { day: "numeric", month: "long", year: "numeric" });
  } catch { /* calendar unavailable */ }
  return { gregorian, hijri };
}

/** Whole days from today to an ISO date (negative when past). */
export function daysFromToday(iso: string): number {
  const d = at(iso);
  const t = new Date();
  t.setHours(12, 0, 0, 0);
  return Math.round((d.getTime() - t.getTime()) / 86_400_000);
}

/** "اليوم", "غداً", "بعد 3 أيام", "منذ يومين"… */
export function relativeDay(iso: string, lang: Lang): string {
  const n = daysFromToday(iso);
  try {
    const s = new Intl.RelativeTimeFormat(locale(lang), { numeric: "auto" }).format(n, "day");
    return s;
  } catch {
    return dateText(iso, lang);
  }
}

/** "12 500,00 د.م." / "12 500,00 MAD" from centimes. */
export function money(cents: number, lang: Lang): string {
  const v = (cents ?? 0) / 100;
  try {
    return new Intl.NumberFormat(lang === "ar" ? "fr-MA" : "fr-MA", { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(v) + (lang === "ar" ? " درهم" : " DH");
  } catch {
    return v.toFixed(2);
  }
}
