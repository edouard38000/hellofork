// TEST-ONLY fake OrderAdapter over the shared fixtures: the cart question, then a done Order.
import type { Box, OrderAdapter, StoreList, WeekId } from "../../contract";
import { CoreError } from "../../contract";
import { formatAmount } from "../../lib/format";
import { type FakeStore, addJob, createFakeStore } from "../fixtures";

const searchUrl = (phrase: string) => `https://www.instacart.com/store/s?k=${encodeURIComponent(phrase)}`;

export function createFakeOrderAdapter(store: FakeStore = createFakeStore()): OrderAdapter {
  const box = (week: WeekId): Box => store.boxes.get(week) ?? { week, people: store.plan?.people ?? 2, recipeIds: [], lines: [] };
  const setLine = (week: WeekId, lineId: string, patch: Partial<Box["lines"][number]>) => {
    const b = box(week);
    if (!b.lines.some((l) => l.id === lineId)) throw new CoreError("not_found", `No line ${lineId} in the ${week} Box.`);
    const next = { ...b, lines: b.lines.map((l) => (l.id === lineId ? { ...l, ...patch } : l)) };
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
    getResult: async (week) => store.orders.get(week) ?? null,
    storeList: async (week): Promise<StoreList> => ({
      week,
      store: store.settings.store,
      items: box(week)
        .lines.filter((l) => !l.pantry)
        .map((l) => ({ lineId: l.id, name: l.name, quantityLabel: l.needs ?? formatAmount(l.amount, l.unit), searchPhrase: l.searchPhrase, searchUrl: searchUrl(l.searchPhrase) })),
    }),
  };
}
