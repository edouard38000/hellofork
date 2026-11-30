// JobsAdapter: screens import `jobs` from here, never real.ts or fake.ts.
import { transport } from "../transport";
import { createJobsAdapter } from "./real";

export type { Job, JobStatus, JobsAdapter } from "../../contract";
export { createJobsAdapter };

export const jobs = createJobsAdapter(transport);
