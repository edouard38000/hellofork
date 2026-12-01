// TEST-ONLY fake VideoImportAdapter: new imports queue; the fixture jobs are the history. "Add to my Box" goes
// through the fake Menu adapter (addToWeek, then setPicks), within the Plan's recipes per week like the core.
import type { VideoImportAdapter } from "../../contract";
import { CoreError } from "../../contract";
import { type FakeStore, addJob, createFakeStore } from "../fixtures";
import { createFakeMenuAdapter } from "../menu/fake";

export function createFakeVideoImportAdapter(store: FakeStore = createFakeStore()): VideoImportAdapter {
  const menu = createFakeMenuAdapter(store);
  return {
    start: async (url, week) => {
      if (!/^https?:\/\//.test(url)) throw new CoreError("invalid_args", "Paste a link to a video.");
      return addJob(store, { kind: "video_import", status: "queued", stepLabel: "Waiting to start", week, sourceUrl: url });
    },
    list: async () => [...store.jobs.values()].filter((j) => j.kind === "video_import").reverse(),
    addToBox: async (recipeId, week, swapOut) => {
      if (store.weeks.find((w) => w.id === week)?.kind === "past") throw new CoreError("invalid", "a past week's Box can't change: pick this week or a coming one");
      const current = await menu.getMenu(week);
      if (current.picks.includes(recipeId)) return { outcome: "picked", menu: current };
      if (swapOut !== null && !current.picks.includes(swapOut)) throw new CoreError("invalid", `${swapOut} isn't picked in ${week}`);
      const picks = current.picks.filter((p) => p !== swapOut);
      if (picks.length >= current.pickLimit) return { outcome: "full", menu: current };
      await menu.addToWeek(recipeId, week);
      return { outcome: "picked", menu: await menu.setPicks(week, [...picks, recipeId]) };
    },
  };
}
