// OrderAdapter: screens import `order` from here, never real.ts or fake.ts.
import { transport } from "../transport";
import { createOrderAdapter } from "./real";

export type { Box, BoxLine, CartAnswer, Job, OrderAdapter, OrderResult, StoreList, WeekId } from "../../contract";
export { createOrderAdapter };

export const order = createOrderAdapter(transport);
