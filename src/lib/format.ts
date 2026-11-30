import type { Unit } from "../contract";
import { UNIT_LABEL } from "../contract";

// Lifted from the earlier recipe-video project (fractions, kitchen reading), moved to US units; the euro, signal and confidence bits dropped.

const FRACTIONS: Record<string, string> = { "0.25": "¼", "0.33": "⅓", "0.5": "½", "0.67": "⅔", "0.75": "¾" };

/** 1.5 → "1½", 0.25 → "¼", 12 → "12", 2.4 → "2.4". */
export function num(v: number): string {
  const whole = Math.floor(v);
  const frac = +(v - whole).toFixed(2);
  const glyph = FRACTIONS[String(frac)];
  if (glyph) return whole ? `${whole}${glyph}` : glyph;
  return Number.isInteger(v) ? String(v) : v.toFixed(1).replace(/\.0$/, "");
}

const PLURAL: Partial<Record<Unit, string>> = { cup: "cups", clove: "cloves", can: "cans", pinch: "pinches" };

/** "12 oz", "1½ tbsp", "2 cloves", "3", "a pinch", "to taste". */
export function formatAmount(amount: number | null, unit: Unit): string {
  if (amount === null || unit === "to_taste") return "to taste";
  if (unit === "pinch") return amount > 1 ? `${num(amount)} pinches` : "a pinch";
  if (unit === "count") return num(amount);
  const label = amount > 1 ? (PLURAL[unit] ?? UNIT_LABEL[unit]) : UNIT_LABEL[unit];
  return `${num(amount)} ${label}`;
}

/** "35 min", "1 h 10 min". */
export function minutesLabel(minutes: number): string {
  if (minutes < 60) return `${minutes} min`;
  const h = Math.floor(minutes / 60);
  const m = minutes % 60;
  return m ? `${h} h ${m} min` : `${h} h`;
}

/** "Instagram", "TikTok", "YouTube", or the host name. */
export function sourceHost(url: string | null): string | null {
  if (!url) return null;
  try {
    const h = new URL(url).hostname.replace(/^www\./, "");
    if (h.includes("instagram")) return "Instagram";
    if (h.includes("tiktok")) return "TikTok";
    if (h.includes("youtu")) return "YouTube";
    return h;
  } catch {
    return null;
  }
}
