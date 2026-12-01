import type { Ingredient } from "../contract";

// Cook mode helpers, lifted from the earlier recipe-video project (pure, tested): durations in a step for timers, and the ingredients a step mentions.

export type Duration = { label: string; seconds: number; index: number };

const UNIT = /^(hours?|hrs?|hr|minutes?|mins?|min|seconds?|secs?|sec)$/i;
const DURATION = /(\d+(?:[.,]\d+)?|an?|half an?)(?:\s*(?:-|–|to)\s*(\d+(?:[.,]\d+)?))?\s*(hours?|hrs?|hr|minutes?|mins?|min|seconds?|secs?|sec)\b/gi;

function unitSeconds(unit: string): number {
  const u = unit.toLowerCase();
  if (u.startsWith("h")) return 3600;
  if (u.startsWith("m")) return 60;
  return 1;
}

const num = (s: string) => (/^half/i.test(s) ? 0.5 : /^an?$/i.test(s) ? 1 : Number(s.replace(",", ".")));

/** "Simmer 8–10 minutes, then rest 1 hour" → [{label: "10 min", seconds: 600}, {label: "1 h", seconds: 3600}]. A range uses its upper end. */
export function parseDurations(text: string): Duration[] {
  const out: Duration[] = [];
  for (const m of text.matchAll(DURATION)) {
    if (!UNIT.test(m[3])) continue;
    const value = m[2] ? num(m[2]) : num(m[1]);
    if (!Number.isFinite(value) || value <= 0) continue;
    const seconds = Math.round(value * unitSeconds(m[3]));
    out.push({ label: durationLabel(seconds), seconds, index: m.index ?? 0 });
  }
  return out;
}

export function durationLabel(seconds: number): string {
  if (seconds >= 3600) {
    const h = Math.floor(seconds / 3600);
    const m = Math.round((seconds % 3600) / 60);
    return m ? `${h} h ${m} min` : `${h} h`;
  }
  if (seconds >= 60) {
    const m = Math.floor(seconds / 60);
    const s = seconds % 60;
    return s ? `${m} min ${s} s` : `${m} min`;
  }
  return `${seconds} s`;
}

/** 0:42, 8:00, 1:05:00. */
export function clock(seconds: number): string {
  const s = Math.max(0, Math.ceil(seconds));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const ss = String(s % 60).padStart(2, "0");
  return h ? `${h}:${String(m).padStart(2, "0")}:${ss}` : `${m}:${ss}`;
}

// Words too generic to point at one ingredient on their own.
const GENERIC = new Set(["fresh", "dried", "large", "small", "medium", "red", "green", "yellow", "white", "black", "ground", "whole", "chopped", "sliced", "light", "dark", "sauce", "powder", "juice", "leaves", "oil", "salt", "sweet", "baby", "extra", "virgin", "plain", "fine", "with", "from"]);

/** The words a step may use for an ingredient: its full name, then each specific word (≥ 4 letters). */
function termsFor(name: string): string[] {
  const n = name.toLowerCase().trim();
  const words = n.split(/[\s,/-]+/).filter((w) => w.length >= 4 && !GENERIC.has(w));
  return [n, ...words.map((w) => w.replace(/(es|s)$/, ""))].filter((t, i, a) => t && a.indexOf(t) === i);
}

const escape = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** Ingredients a step mentions, in recipe order. */
export function mentionedIngredients<I extends Pick<Ingredient, "name">>(step: string, ingredients: I[]): I[] {
  const t = step.toLowerCase();
  return ingredients.filter((ing) => termsFor(ing.name).some((term) => new RegExp(`\\b${escape(term)}(e?s)?\\b`).test(t)));
}

/** The step split into plain text and highlighted ingredient mentions. */
export function highlight(step: string, ingredients: Pick<Ingredient, "name">[]): { text: string; hit: boolean }[] {
  const terms = ingredients.flatMap((i) => termsFor(i.name)).sort((a, b) => b.length - a.length);
  if (!terms.length) return [{ text: step, hit: false }];
  const re = new RegExp(`\\b(${terms.map(escape).join("|")})(e?s)?\\b`, "gi");
  const out: { text: string; hit: boolean }[] = [];
  let last = 0;
  for (const m of step.matchAll(re)) {
    const i = m.index ?? 0;
    if (i > last) out.push({ text: step.slice(last, i), hit: false });
    out.push({ text: m[0], hit: true });
    last = i + m[0].length;
  }
  if (last < step.length) out.push({ text: step.slice(last), hit: false });
  return out;
}

// ----- Step timers (ticket #59). Cook mode keeps every step's timer here, outside the step on screen, so a
// running timer keeps counting when the cook moves to another step and back. Pure: `now` is passed in (ms).

/** One step's countdown. Running while `endsAt` is set; paused or not started otherwise (`left` seconds). */
export interface StepTimer {
  /** The step it belongs to (`Step.index`). */
  step: number;
  /** Its full length in seconds. */
  seconds: number;
  /** Seconds left while it isn't running. */
  left: number;
  /** When it reaches zero (ms since the epoch) while running, else null. */
  endsAt: number | null;
  /** When it reached zero (ms), once it has rung; null before. A timer rings once. */
  rangAt: number | null;
}

/** Every step's timer, by step number. */
export type StepTimers = Readonly<Record<number, StepTimer>>;

/** How long a finished timer flashes, in ms. */
export const FLASH_MS = 1500;

export function newTimer(step: number, seconds: number): StepTimer {
  return { step, seconds, left: seconds, endsAt: null, rangAt: null };
}

/** Seconds left at `now`. */
export function timeLeft(t: StepTimer, now: number): number {
  return t.endsAt === null ? t.left : Math.max(0, (t.endsAt - now) / 1000);
}

export const isRunning = (t: StepTimer) => t.endsAt !== null;
/** It reached zero and hasn't been started again. */
export const isDone = (t: StepTimer) => t.rangAt !== null;
/** It reached zero less than [`FLASH_MS`] ago. */
export const isFlashing = (t: StepTimer, now: number) => t.rangAt !== null && now - t.rangAt < FLASH_MS;

/** Starts (or resumes) it from what is left, or from the full length once it has finished. */
export function startTimer(t: StepTimer, now: number): StepTimer {
  const from = t.rangAt === null && t.left > 0 ? t.left : t.seconds;
  return { ...t, left: from, endsAt: now + from * 1000, rangAt: null };
}

export function pauseTimer(t: StepTimer, now: number): StepTimer {
  return t.endsAt === null ? t : { ...t, left: timeLeft(t, now), endsAt: null };
}

export function resetTimer(t: StepTimer): StepTimer {
  return { ...t, left: t.seconds, endsAt: null, rangAt: null };
}

/** Stops the timers that reached zero by `now` and marks them rung. `rung` lists the steps that just finished
 *  (each timer once: a stopped timer never rings again until it is started again). */
export function tickTimers(timers: StepTimers, now: number): { timers: StepTimers; rung: number[] } {
  const rung: number[] = [];
  const next: Record<number, StepTimer> = { ...timers };
  for (const t of Object.values(timers)) {
    if (t.endsAt !== null && t.endsAt <= now) {
      next[t.step] = { ...t, left: 0, endsAt: null, rangAt: now };
      rung.push(t.step);
    }
  }
  return rung.length ? { timers: next, rung } : { timers, rung };
}

/** The timers to show in the bar on every step: running or just finished, by step number. */
export function liveTimers(timers: StepTimers): StepTimer[] {
  return Object.values(timers)
    .filter((t) => isRunning(t) || isDone(t))
    .sort((a, b) => a.step - b.step);
}
