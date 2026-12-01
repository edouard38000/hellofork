// TEST-ONLY fake MenuAdapter over the shared fixtures.
import type { Menu, MenuAdapter, PastWeek, Plan, Taste, WeekId } from "../../contract";
import { CoreError, MAX_GOALS, proteinsFor } from "../../contract";
import { type FakeStore, PLAN_PER_SERVING_USD, addJob, createFakeStore } from "../fixtures";

function emptyMenu(store: FakeStore, week: WeekId): Menu {
  return { week, status: "empty", cards: [], picks: [], pickLimit: store.plan?.recipesPerWeek ?? 3, jobId: null, error: null, suggestedPicks: [], note: null };
}

/** Like the core when it reads a Menu: the "Pick for me" order follows the Plan's preferences, then any card. */
function withSuggestions(store: FakeStore, menu: Menu): Menu {
  const prefs = store.plan?.preferences ?? [];
  const order = [...prefs.flatMap((p) => menu.cards.filter((c) => c.preferences.includes(p))), ...menu.cards].map((c) => c.id);
  return { ...menu, suggestedPicks: [...new Set(order)] };
}

/** Like the core's `Plan::check_tastes`: a taste on one list once, liked proteins the diet offers. */
function tastesProblem(plan: Plan): string | null {
  const all = [...plan.tastes.likes, ...plan.tastes.dislikes];
  const key = (t: Taste) => `${t.kind}:${t.option}`;
  const likes = new Set(plan.tastes.likes.map(key));
  const seen = new Set<string>();
  const offered = proteinsFor(plan.diet);
  for (const t of all) {
    if (seen.has(key(t))) return likes.has(key(t)) && plan.tastes.dislikes.some((d) => key(d) === key(t)) ? `${t.option} is both liked and disliked` : `${t.option} is listed twice`;
    seen.add(key(t));
    if (t.kind === "protein" && likes.has(key(t)) && !offered.includes(t.option)) return `${t.option} isn't a protein a ${plan.diet ?? "everything"} plan offers`;
  }
  // Like the core's goals rule (#106): up to 3 of each, none twice.
  for (const [list, what] of [
    [plan.goals, "goals"],
    [plan.nutritionGoals, "nutrition goals"],
  ] as const) {
    if (list.length > MAX_GOALS) return `pick up to ${MAX_GOALS} ${what}`;
    if (new Set<string>(list).size !== list.length) return `one of the ${what} is picked twice`;
  }
  return null;
}

/** Like the core when it reads a Menu: each card keeps only the badges of the Plan's nutrition goals, in its order. */
function withBadges(store: FakeStore, menu: Menu): Menu {
  const goals = store.plan?.nutritionGoals ?? [];
  return { ...menu, cards: menu.cards.map((c) => ({ ...c, badges: goals.flatMap((g) => c.badges.filter((b) => b.goal === g)) })) };
}

export function createFakeMenuAdapter(store: FakeStore = createFakeStore()): MenuAdapter {
  // The store keeps every badge a card's Recipe meets (the core derives them on each read); only what leaves the
  // adapter is kept to the Plan's nutrition goals, so a Plan change shows the other badges again.
  const raw = (week: WeekId) => withSuggestions(store, store.menus.get(week) ?? emptyMenu(store, week));
  const menuOf = (week: WeekId) => withBadges(store, raw(week));
  return {
    getPlan: async () => store.plan,
    savePlan: async (plan) => {
      const problem = tastesProblem(plan);
      if (problem) throw new CoreError("invalid", problem);
      return (store.plan = plan);
    },
    listWeeks: async () => store.weeks.filter((w) => w.kind !== "past"),
    getMenu: async (week) => menuOf(week),
    writeMenu: async (week) => {
      const job = addJob(store, { kind: "menu", status: "writing", stepLabel: "Writing your cards", week, progress: { done: 0, total: (store.plan?.recipesPerWeek ?? 3) * 3 } });
      // Like the core, cards the person brought (Past weeks, a video) stay with their picks; the fake can't tell
      // who brought a card, so it keeps every card already there.
      const before = raw(week);
      store.menus.set(week, { ...emptyMenu(store, week), status: "writing", jobId: job.id, cards: before.cards, picks: before.picks });
      return job;
    },
    setPicks: async (week, picks) => {
      const menu = raw(week);
      if (picks.length > menu.pickLimit) throw new CoreError("invalid", `Pick up to ${menu.pickLimit} recipes.`);
      const unknown = picks.find((id) => !menu.cards.some((c) => c.id === id));
      if (unknown) throw new CoreError("not_found", `${unknown} is not on this Menu.`);
      const next = { ...menu, picks };
      store.menus.set(week, next);
      return withBadges(store, next);
    },
    swapCard: async (week, recipeId) => {
      const menu = raw(week);
      const old = menu.cards.find((c) => c.id === recipeId);
      if (!old) throw new CoreError("not_found", `${recipeId} is not on this Menu.`);
      // Like the core when its job ends: a new card in the old one's place, which takes its pick.
      const id = `r_swap_${store.seq + 1}`;
      // Its Recipe isn't written yet, so it wears no badges and has no Price estimate (the core's card_row gives
      // neither without a Recipe).
      const card = { ...old, id, title: `Swapped ${old.title}`, cooked: false, badges: [], priceEstimate: null };
      store.menus.set(week, {
        ...menu,
        cards: menu.cards.map((c) => (c.id === recipeId ? card : c)),
        picks: menu.picks.map((p) => (p === recipeId ? id : p)),
      });
      return addJob(store, { kind: "swap", status: "done", stepLabel: `Swapped in ${card.title}`, week, recipeId: id });
    },
    listPastWeeks: async () =>
      store.weeks
        // Like the core: every past week, and every Ordered week (it moves to Past weeks before it ends).
        .filter((w) => w.kind === "past" || w.ordered)
        .reverse()
        .map((week): PastWeek => {
          // The fixtures hold one Menu; a past week shows its cards as that week's picks.
          const cards = [...store.menus.values()][0]?.cards ?? [];
          return { week, picks: cards.slice(0, week.picks), order: store.orders.get(week.id) ?? null };
        }),
    addToWeek: async (recipeId, week) => {
      const source = [...store.menus.values()].flatMap((m) => m.cards).find((c) => c.id === recipeId);
      if (!source) throw new CoreError("not_found", `${recipeId} is not a known recipe.`);
      const menu = raw(week);
      const next: Menu = { ...menu, status: menu.status === "empty" ? "ready" : menu.status, cards: menu.cards.some((c) => c.id === recipeId) ? menu.cards : [...menu.cards, { ...source, cooked: false }] };
      store.menus.set(week, next);
      return withBadges(store, next);
    },
    // Like the core's `plan_estimate`: the typical serving × people × recipes, to the cent.
    priceEstimate: async (people, recipesPerWeek) => ({
      totalUsd: Math.round(PLAN_PER_SERVING_USD * people * recipesPerWeek * 100) / 100,
      perServingUsd: PLAN_PER_SERVING_USD,
      partial: false,
    }),
    markOrdered: async (week, ordered) => {
      const at = store.weeks.findIndex((w) => w.id === week);
      if (at < 0) throw new CoreError("invalid_args", `not a week the fixtures know: ${week}`);
      const before = store.weeks[at];
      // Like the core: marking an Ordered week again keeps when it was first marked.
      const next = { ...before, ordered, orderedAt: ordered ? (before.orderedAt ?? store.now()) : null };
      store.weeks[at] = next;
      return next;
    },
  };
}
