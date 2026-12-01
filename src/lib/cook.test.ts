import { describe, expect, it } from "vitest";
import type { Ingredient } from "../contract";
import {
  FLASH_MS,
  clock,
  highlight,
  isDone,
  isFlashing,
  isRunning,
  liveTimers,
  mentionedIngredients,
  newTimer,
  parseDurations,
  pauseTimer,
  resetTimer,
  startTimer,
  tickTimers,
  timeLeft,
  type StepTimers,
} from "./cook";

const ing = (name: string): Ingredient => ({ id: name, name, amount: 1, unit: "count", pantry: false, note: null });

describe("cook mode: durations", () => {
  it("reads minutes, hours, seconds, ranges and words", () => {
    expect(parseDurations("Fry for 8 minutes.").map((d) => d.seconds)).toEqual([480]);
    expect(parseDurations("Rest 1 hour, then bake 25 min").map((d) => [d.seconds, d.label])).toEqual([
      [3600, "1 h"],
      [1500, "25 min"],
    ]);
    expect(parseDurations("Blitz 30 sec").map((d) => d.seconds)).toEqual([30]);
    expect(parseDurations("Simmer 8–10 minutes")[0]).toMatchObject({ seconds: 600, label: "10 min" });
    expect(parseDurations("Simmer 15 to 20 mins")[0].seconds).toBe(1200);
    expect(parseDurations("Marinate for an hour")[0].seconds).toBe(3600);
    expect(parseDurations("Chill for half an hour")[0].seconds).toBe(1800);
    expect(parseDurations("Cook 1.5 hours")[0].label).toBe("1 h 30 min");
  });

  it("ignores numbers that aren't durations", () => {
    expect(parseDurations("Add 2 eggs and 200 g flour at 180 °C")).toEqual([]);
    expect(parseDurations("Mince the garlic")).toEqual([]);
  });

  it("formats a countdown", () => {
    expect(clock(480)).toBe("8:00");
    expect(clock(41.2)).toBe("0:42");
    expect(clock(3900)).toBe("1:05:00");
  });
});

describe("cook mode: ingredients in a step", () => {
  const ings = [ing("Chicken thighs"), ing("Lemon"), ing("Garlic"), ing("Fresh thyme"), ing("Olive oil")];
  it("finds the ingredients a step mentions, by full name or a specific word", () => {
    const used = mentionedIngredients("Marinate the chicken in lemon, garlic and thyme for 10 minutes.", ings);
    expect(used.map((i) => i.name)).toEqual(["Chicken thighs", "Lemon", "Garlic", "Fresh thyme"]);
    expect(mentionedIngredients("Roast at 220 °C.", ings)).toEqual([]);
  });
  it("highlights those words in the text", () => {
    const parts = highlight("Add the lemons and thyme.", [ing("Lemon"), ing("Fresh thyme")]);
    expect(parts.filter((p) => p.hit).map((p) => p.text)).toEqual(["lemons", "thyme"]);
    expect(parts.map((p) => p.text).join("")).toBe("Add the lemons and thyme.");
  });
});

describe("cook mode: step timers", () => {
  const T0 = 1_000_000;

  it("counts down from start, pauses, resumes from what is left and resets", () => {
    let t = newTimer(2, 900);
    expect(isRunning(t)).toBe(false);
    expect(timeLeft(t, T0)).toBe(900);
    t = startTimer(t, T0);
    expect(isRunning(t)).toBe(true);
    expect(timeLeft(t, T0 + 65_000)).toBe(835);
    t = pauseTimer(t, T0 + 65_000);
    expect(isRunning(t)).toBe(false);
    // Paused: time passing changes nothing.
    expect(timeLeft(t, T0 + 500_000)).toBe(835);
    t = startTimer(t, T0 + 500_000);
    expect(timeLeft(t, T0 + 510_000)).toBe(825);
    t = resetTimer(pauseTimer(t, T0 + 510_000));
    expect(timeLeft(t, T0 + 510_000)).toBe(900);
    expect(isRunning(t)).toBe(false);
  });

  it("rings once when it reaches zero, then restarts from the full length", () => {
    const start = startTimer(newTimer(3, 60), T0);
    let timers: StepTimers = { 3: start, 5: newTimer(5, 120) };
    let tick = tickTimers(timers, T0 + 59_000);
    expect(tick.rung).toEqual([]);
    expect(tick.timers).toBe(timers);
    tick = tickTimers(timers, T0 + 60_250);
    expect(tick.rung).toEqual([3]);
    timers = { ...tick.timers };
    expect(isDone(timers[3])).toBe(true);
    expect(isRunning(timers[3])).toBe(false);
    expect(timeLeft(timers[3], T0 + 90_000)).toBe(0);
    expect(isFlashing(timers[3], T0 + 60_250 + FLASH_MS - 1)).toBe(true);
    expect(isFlashing(timers[3], T0 + 60_250 + FLASH_MS)).toBe(false);
    // Later ticks never ring it again.
    expect(tickTimers(timers, T0 + 70_000).rung).toEqual([]);
    expect(tickTimers(timers, T0 + 999_000).rung).toEqual([]);
    const again = startTimer(timers[3], T0 + 100_000);
    expect(isDone(again)).toBe(false);
    expect(timeLeft(again, T0 + 100_000)).toBe(60);
  });

  it("lists running and finished timers for the bar, by step number", () => {
    const timers = {
      4: startTimer(newTimer(4, 60), T0),
      2: startTimer(newTimer(2, 600), T0),
      5: newTimer(5, 120),
      6: pauseTimer(startTimer(newTimer(6, 120), T0), T0 + 1000),
    };
    expect(liveTimers(timers).map((t) => t.step)).toEqual([2, 4]);
    const { timers: after } = tickTimers(timers, T0 + 61_000);
    expect(liveTimers(after).map((t) => [t.step, isDone(t)])).toEqual([
      [2, false],
      [4, true],
    ]);
    expect(liveTimers({ ...after, 4: resetTimer(after[4]) }).map((t) => t.step)).toEqual([2]);
  });
});
