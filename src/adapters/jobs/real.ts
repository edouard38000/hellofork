import type { JobsAdapter, Transport } from "../../contract";

/** The real JobsAdapter: each method is one core API call (ticket #3 and each job kind's ticket fills the core side). */
export function createJobsAdapter(t: Transport): JobsAdapter {
  return {
    get: (id: string) => t.call("jobs.get", { id }),
  };
}
