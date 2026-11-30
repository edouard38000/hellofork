// PhotosAdapter: screens import `photos` from here, never real.ts or fake.ts.
import { transport } from "../transport";
import { createPhotosAdapter, photoSrc } from "./real";

export type { Photo, PhotoSource, PhotosAdapter } from "../../contract";
export { createPhotosAdapter, photoSrc };

export const photos = createPhotosAdapter(transport);
