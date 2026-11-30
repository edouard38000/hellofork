// TEST-ONLY fake JobsAdapter over the shared store (fixture jobs plus the ones the other fakes start).
import type { JobsAdapter } from "../../contract";
import { CoreError } from "../../contract";
import { type FakeStore, createFakeStore } from "../fixtures";

export function createFakeJobsAdapter(store: FakeStore = createFakeStore()): JobsAdapter {
  return {
    get: async (id) => {
      const job = store.jobs.get(id);
      if (!job) throw new CoreError("not_found", `No job ${id}.`);
      return job;
    },
  };
}
