import { describe, expect, it } from "vitest";
import type { Ingredient } from "../contract";
import { clock, highlight, mentionedIngredients, parseDurations } from "./cook";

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
