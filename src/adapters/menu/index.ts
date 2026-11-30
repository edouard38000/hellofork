// MenuAdapter: screens import `menu` from here, never real.ts or fake.ts.
import { transport } from "../transport";
import { createMenuAdapter } from "./real";

export type { Job, Menu, MenuAdapter, PastWeek, Plan, RecipeId, WeekId, WeekSummary } from "../../contract";
export { createMenuAdapter };

export const menu = createMenuAdapter(transport);
