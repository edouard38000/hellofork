// TEST-ONLY fake VideoImportAdapter: new imports queue; the fixture jobs are the history.
import type { VideoImportAdapter } from "../../contract";
import { CoreError } from "../../contract";
import { type FakeStore, addJob, createFakeStore } from "../fixtures";

export function createFakeVideoImportAdapter(store: FakeStore = createFakeStore()): VideoImportAdapter {
  return {
    start: async (url, week) => {
      if (!/^https?:\/\//.test(url)) throw new CoreError("invalid_args", "Paste a link to a video.");
      return addJob(store, { kind: "video_import", status: "queued", stepLabel: "Waiting to start", week, sourceUrl: url });
    },
    list: async () => [...store.jobs.values()].filter((j) => j.kind === "video_import").reverse(),
  };
}
