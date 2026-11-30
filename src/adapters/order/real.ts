import type { CartAnswer, OrderAdapter, Transport, WeekId } from "../../contract";

/** The real OrderAdapter: each method is one core API call (ticket #7, #10 fills the core side). */
export function createOrderAdapter(t: Transport): OrderAdapter {
  return {
    getBox: (week: WeekId) => t.call("order.getBox", { week }),
    setPantry: (week: WeekId, lineId: string, pantry: boolean) => t.call("order.setPantry", { week, lineId, pantry }),
    setChecked: (week: WeekId, lineId: string, checked: boolean) => t.call("order.setChecked", { week, lineId, checked }),
    start: (week: WeekId) => t.call("order.start", { week }),
    answer: (jobId: string, answer: CartAnswer) => t.call("order.answer", { jobId, answer }),
    getResult: (week: WeekId) => t.call("order.getResult", { week }),
    storeList: (week: WeekId) => t.call("order.storeList", { week }),
  };
}
