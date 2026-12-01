// TEST-ONLY: the shared fixtures (src/data/fixtures, also parsed by the Rust tests) as one mutable store the fakes
// share. Never imported by the app.
import type { Box, Companion, CookbookSource, Job, Menu, OrderResult, Plan, Recipe, RecipeCard, Settings, Stars, WeekSummary } from "../contract";
import boxJson from "../data/fixtures/box.json";
import jobsJson from "../data/fixtures/jobs.json";
import menuJson from "../data/fixtures/menu.json";
import orderJson from "../data/fixtures/order-result.json";
import planJson from "../data/fixtures/plan.json";
import recipesJson from "../data/fixtures/recipes.json";
import settingsJson from "../data/fixtures/settings.json";
import weeksJson from "../data/fixtures/weeks.json";

/** Ticket #107: the core's typical Price estimate per serving for a Plan's week (`crate::prices::plan_estimate`);
 *  the Rust test `prices::the_fixtures_hold_the_cores_prices` keeps it equal to the core's. */
export const PLAN_PER_SERVING_USD = 3.15;

export const fixtures = {
  box: boxJson as Box,
  jobs: jobsJson as Job[],
  menu: menuJson as Menu,
  orderResult: orderJson as OrderResult,
  plan: planJson as Plan,
  recipes: recipesJson as Recipe[],
  settings: settingsJson as Settings,
  weeks: weeksJson as WeekSummary[],
};

export interface FakeStore {
  plan: Plan | null;
  weeks: WeekSummary[];
  menus: Map<string, Menu>;
  recipes: Map<string, Recipe>;
  boxes: Map<string, Box>;
  orders: Map<string, OrderResult>;
  jobs: Map<string, Job>;
  settings: Settings;
  companion: Companion;
  /** Links `settings.openExternal` was asked to open. */
  opened: string[];
  awake: boolean;
  /** The Cookbook (ticket #108), oldest first: the imported fixture Recipe is in it, as the core's migration does. */
  cookbook: Map<string, { source: CookbookSource; savedAt: string }>;
  /** Ratings by Recipe id. */
  ratings: Map<string, Stars>;
  /** ticket #109: what "Copy recipe" put on the clipboard and what "Share…" sent to the share sheet. */
  clipboard: string[];
  shared: string[];
  /** For new job ids and timestamps. */
  seq: number;
  now: () => string;
}

/** A fresh copy of the fixtures, safe to mutate. */
export function createFakeStore(): FakeStore {
  const f = structuredClone(fixtures);
  return {
    plan: f.plan,
    weeks: f.weeks,
    menus: new Map([[f.menu.week, f.menu]]),
    recipes: new Map(f.recipes.map((r) => [r.id, r])),
    boxes: new Map([[f.box.week, f.box]]),
    orders: new Map([[f.orderResult.week, f.orderResult]]),
    jobs: new Map(f.jobs.map((j) => [j.id, j])),
    settings: f.settings,
    companion: { running: false, url: null, token: null, qrSvg: null, address: null, addresses: [] },
    opened: [],
    awake: false,
    cookbook: new Map(f.recipes.filter((r) => r.origin.kind === "video_import").map((r) => [r.id, { source: "imported" as const, savedAt: r.createdAt }])),
    ratings: new Map(),
    clipboard: [],
    shared: [],
    seq: 0,
    now: () => "2026-11-30T12:00:00Z",
  };
}

/** A new job in the store. */
export function addJob(store: FakeStore, job: Partial<Job> & Pick<Job, "kind" | "status" | "stepLabel">): Job {
  store.seq += 1;
  const full: Job = {
    id: `j_fake_${store.seq}`,
    progress: null,
    week: null,
    recipeId: null,
    orderId: null,
    sourceUrl: null,
    question: null,
    error: null,
    createdAt: store.now(),
    updatedAt: store.now(),
    ...job,
  };
  store.jobs.set(full.id, full);
  return full;
}

/** Tests: move a fake job on (to "done" by default), as the core would while the test waits. */
export function advanceJob(store: FakeStore, id: string, patch: Partial<Job> = { status: "done", stepLabel: "Done" }): Job {
  const job = store.jobs.get(id);
  if (!job) throw new Error(`no fake job ${id}`);
  const next = { ...job, ...patch, updatedAt: store.now() };
  store.jobs.set(id, next);
  return next;
}

/** Ticket #142, like the core's `card_row`: a stored card wears only the badges of the Plan's nutrition goals, in the
 *  Plan's order. The store keeps every badge; each fake that hands out a card (Menu, Past weeks, Cookbook, Similar)
 *  goes through this one place. */
export function planBadges(store: FakeStore, card: RecipeCard): RecipeCard {
  const goals = store.plan?.nutritionGoals ?? [];
  return { ...card, badges: goals.flatMap((g) => card.badges.filter((b) => b.goal === g)) };
}
