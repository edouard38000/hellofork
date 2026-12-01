// Price estimates (ticket #107): how the screens word the core's figures. The core works every figure out from
// bundled public US average prices (BLS, USDA ERS); HelloFork never reads a price from Instacart, so every figure
// is called an estimate, and a "partial estimate" when something in it couldn't be priced.
import type { PriceEstimate, WeekPriceEstimate } from "../contract";

/** The line every price figure carries on its screen. */
export const REAL_TOTAL_NOTE = "Instacart shows the real total.";

/** Where the figures come from. */
export const PRICE_SOURCE = "From public US average prices (BLS, USDA).";

/** 3.06 → "$3.06", 28.9 → "$28.90". */
export function usd(amount: number): string {
  return `$${amount.toFixed(2)}`;
}

/** "estimate", or "partial estimate" when something in it couldn't be priced. */
export function estimateWord(e: { partial: boolean }): "estimate" | "partial estimate" {
  return e.partial ? "partial estimate" : "estimate";
}

/** A card's figure: "$3.06 per serving · estimate". */
export function servingLabel(e: PriceEstimate): string {
  return `${usd(e.perServingUsd)} per serving · ${estimateWord(e)}`;
}

/** A week's figure: "$28.90 a week · $4.82 per serving · partial estimate". */
export function weekLabel(e: WeekPriceEstimate): string {
  return `${usd(e.totalUsd)} a week · ${usd(e.perServingUsd)} per serving · ${estimateWord(e)}`;
}
