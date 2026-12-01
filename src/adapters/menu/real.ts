import type { MenuAdapter, Plan, RecipeId, Transport, WeekId } from "../../contract";

/** The real MenuAdapter: each method is one core API call (ticket #3, #8, #11 fills the core side). */
export function createMenuAdapter(t: Transport): MenuAdapter {
  return {
    getPlan: () => t.call("menu.getPlan"),
    savePlan: (plan: Plan) => t.call("menu.savePlan", { plan }),
    listWeeks: () => t.call("menu.listWeeks"),
    getMenu: (week: WeekId) => t.call("menu.getMenu", { week }),
    writeMenu: (week: WeekId) => t.call("menu.writeMenu", { week }),
    setPicks: (week: WeekId, picks: RecipeId[]) => t.call("menu.setPicks", { week, picks }),
    swapCard: (week: WeekId, recipeId: RecipeId) => t.call("menu.swapCard", { week, recipeId }),
    listPastWeeks: () => t.call("menu.listPastWeeks"),
    addToWeek: (recipeId: RecipeId, week: WeekId) => t.call("menu.addToWeek", { recipeId, week }),
    markOrdered: (week: WeekId, ordered: boolean) => t.call("menu.markOrdered", { week, ordered }),
    priceEstimate: (people: number, recipesPerWeek: number) => t.call("menu.priceEstimate", { people, recipesPerWeek }),
  };
}
