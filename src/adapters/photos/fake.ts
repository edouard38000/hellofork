// TEST-ONLY fake PhotosAdapter: answers with the fixture Recipes' photos.
import type { PhotosAdapter } from "../../contract";
import { type FakeStore, createFakeStore } from "../fixtures";
import { photoSrc } from "./real";

export function createFakePhotosAdapter(store: FakeStore = createFakeStore()): PhotosAdapter {
  return {
    find: async (query) => {
      const words = query.toLowerCase().split(/\s+/);
      const hit = [...store.recipes.values()].find((r) => r.photo && words.some((w) => r.photoQuery.toLowerCase().includes(w)));
      return hit?.photo ?? null;
    },
    src: (photo) => photoSrc(photo, { fileUrl: (path) => `/files/${path}` }),
  };
}
