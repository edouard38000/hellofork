// TEST-ONLY fake CookbookAdapter over the shared fixtures. Like the core: an entry's card is the newest stored card
// (cooked mark cleared); "Put on a week" is Video import's "Add to my Box", within the Plan's recipes per week.
import type { CookbookAdapter, CookbookStatus, RecipeCard, RecipeId } from "../../contract";
import { CoreError } from "../../contract";
import { type FakeStore, createFakeStore, planBadges } from "../fixtures";
import { createFakeVideoImportAdapter } from "../video-import/fake";

/** The newest card stored for a Recipe, in any week, with the Plan's badges only (ticket #142). */
export function cardOf(store: FakeStore, id: RecipeId): RecipeCard | null {
  const cards = [...store.menus.values()].reverse().flatMap((m) => m.cards);
  const card = cards.find((c) => c.id === id);
  return card ? planBadges(store, { ...card, cooked: false }) : null;
}

export function cookbookStatus(store: FakeStore, recipeId: RecipeId): CookbookStatus {
  const saved = store.cookbook.get(recipeId);
  return { recipeId, source: saved?.source ?? null, savedAt: saved?.savedAt ?? null, rating: store.ratings.get(recipeId) ?? null };
}

/** Throws not_found unless the Recipe or one of its cards is known. */
export function knownRecipe(store: FakeStore, recipeId: RecipeId) {
  if (!store.recipes.has(recipeId) && !cardOf(store, recipeId)) throw new CoreError("not_found", `No recipe ${recipeId}.`);
}

export function createFakeCookbookAdapter(store: FakeStore = createFakeStore()): CookbookAdapter {
  const videoImport = createFakeVideoImportAdapter(store);
  return {
    list: async () =>
      [...store.cookbook.entries()]
        .flatMap(([id, saved]) => {
          const card = cardOf(store, id);
          return card ? [{ card, source: saved.source, savedAt: saved.savedAt, rating: store.ratings.get(id) ?? null }] : [];
        })
        .reverse(),
    get: async (recipeId) => cookbookStatus(store, recipeId),
    save: async (recipeId) => {
      knownRecipe(store, recipeId);
      if (!store.cookbook.has(recipeId)) store.cookbook.set(recipeId, { source: "saved", savedAt: store.now() });
      return cookbookStatus(store, recipeId);
    },
    unsave: async (recipeId) => {
      store.cookbook.delete(recipeId);
      return cookbookStatus(store, recipeId);
    },
    putOnWeek: async (recipeId, week, swapOut) => {
      // Like the core's add_to_box: a card whose Recipe isn't written isn't a Recipe yet.
      if (!store.recipes.has(recipeId)) throw new CoreError("not_found", `recipe ${recipeId} not found`);
      return videoImport.addToBox(recipeId, week, swapOut);
    },
  };
}
