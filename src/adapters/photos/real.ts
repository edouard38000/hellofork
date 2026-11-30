import type { Photo, PhotosAdapter, Transport } from "../../contract";

/** The real PhotosAdapter: `find` is one core API call (ticket #6); `src` resolves a Photo for an <img>. */
export function createPhotosAdapter(t: Transport): PhotosAdapter {
  return {
    find: (query: string) => t.call("photos.find", { query }),
    src: (photo: Photo) => photoSrc(photo, t),
  };
}

/** A remote photo loads from its url; a photo in the data folder (a video frame) through the transport. */
export function photoSrc(photo: Photo, t: Pick<Transport, "fileUrl">): string {
  if (photo.url) return photo.url;
  if (photo.file) return t.fileUrl(photo.file);
  return "";
}
