// TEST-ONLY fake OrderAdapter over the shared fixtures: the cart question, then a done Order.
import type { Box, BoxLine, OrderAdapter, OrderResult, Store, StoreList, WeekId, WeekPriceEstimate } from "../../contract";
import { CoreError } from "../../contract";
import { formatAmount } from "../../lib/format";
import { type FakeStore, addJob, createFakeStore } from "../fixtures";

/** Like the core's `store_url`: the Store's Instacart storefront for an Instacart slug, else Instacart's home page. */
const storeUrl = (s: Store) => (s.source === "instacart" && /^[a-z0-9][a-z0-9_-]*$/.test(s.id) ? `https://www.instacart.com/store/${s.id}/storefront` : "https://www.instacart.com/");
/** Like the core's `order.getResult`: a result without a checkout link reads back with the Store's page (#101). */
const withLink = (r: OrderResult | null): OrderResult | null => (r && !r.checkoutUrl ? { ...r, checkoutUrl: storeUrl(r.store) } : r);
/** Like the core's `box_estimate`: the Order lines' prices, per serving for people × recipes; null when none of
 *  them is priced. */
function boxEstimate(lines: BoxLine[], people: number, recipes: number): WeekPriceEstimate | null {
  const order = lines.filter((l) => !l.pantry);
  const priced = order.filter((l) => l.priceUsd !== null);
  const servings = people * recipes;
  if (!priced.length || !servings) return null;
  const total = priced.reduce((s, l) => s + (l.priceUsd ?? 0), 0);
  const cents = (v: number) => Math.round(v * 100) / 100;
  return { totalUsd: cents(total), perServingUsd: cents(total / servings), partial: priced.length < order.length };
}
const searchUrl = (phrase: string) => `https://www.instacart.com/store/s?k=${encodeURIComponent(phrase)}`;

export function createFakeOrderAdapter(store: FakeStore = createFakeStore()): OrderAdapter {
  const box = (week: WeekId): Box => store.boxes.get(week) ?? { week, people: store.plan?.people ?? 2, recipeIds: [], lines: [], priceEstimate: null };
  const setLine = (week: WeekId, lineId: string, patch: Partial<Box["lines"][number]>) => {
    const b = box(week);
    if (!b.lines.some((l) => l.id === lineId)) throw new CoreError("not_found", `No line ${lineId} in the ${week} Box.`);
    const lines = b.lines.map((l) => (l.id === lineId ? { ...l, ...patch } : l));
    // Like the core, which rebuilds the Box: a Pantry move changes the Price estimate.
    const next = { ...b, lines, priceEstimate: boxEstimate(lines, b.people, b.recipeIds.length) };
    store.boxes.set(week, next);
    return next;
  };
  return {
    getBox: async (week) => box(week),
    setPantry: async (week, lineId, pantry) => setLine(week, lineId, { pantry, pantrySetByYou: true }),
    setChecked: async (week, lineId, checked) => setLine(week, lineId, { checked }),
    start: async (week) => addJob(store, { kind: "order", status: "waiting_for_you", stepLabel: "Your cart already has items", week, question: { itemCount: 2, items: ["Oat milk", "Bananas"] } }),
    answer: async (jobId, answer) => {
      const job = store.jobs.get(jobId);
      if (!job || job.kind !== "order") throw new CoreError("not_found", `No Order job ${jobId}.`);
      if (job.status !== "waiting_for_you") throw new CoreError("invalid", "This Order is not waiting for an answer.");
      const result = store.orders.get(job.week ?? "") ?? null;
      const next =
        answer === "cancel"
          ? { ...job, status: "cancelled" as const, stepLabel: "Cancelled: nothing was added", question: null }
          : { ...job, status: "done" as const, stepLabel: "Your cart is ready", question: null, orderId: result?.id ?? null };
      store.jobs.set(jobId, next);
      return next;
    },
    getResult: async (week) => withLink(store.orders.get(week) ?? null),
    storeList: async (week): Promise<StoreList> => ({
      week,
      store: store.settings.store,
      items: box(week)
        .lines.filter((l) => !l.pantry)
        .map((l) => ({ lineId: l.id, name: l.name, quantityLabel: l.needs ?? formatAmount(l.amount, l.unit), searchPhrase: l.searchPhrase, searchUrl: searchUrl(l.searchPhrase) })),
    }),
  };
}
