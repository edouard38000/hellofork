// The desktop Share… path: sharekit rejects with "Share cancelled" when the person closes the share sheet
// (0.4 on macOS and Windows). That is not an error to show.
import { afterEach, expect, test, vi } from "vitest";

const shareText = vi.fn();
vi.mock("@choochmeque/tauri-plugin-sharekit-api", () => ({ shareText }));
vi.mock("../transport", () => ({ isTauri: () => true }));

import { createShareAdapter } from "./real";

afterEach(() => shareText.mockReset());

test("Share… hands the text to the OS share sheet", async () => {
  shareText.mockResolvedValue(undefined);
  await createShareAdapter().share("Lemon chicken");
  expect(shareText).toHaveBeenCalledWith("Lemon chicken");
});

test("closing the share sheet is not an error", async () => {
  shareText.mockRejectedValue("Share cancelled");
  await expect(createShareAdapter().share("Lemon chicken")).resolves.toBeUndefined();
});

test("a real share failure still reaches the screen", async () => {
  shareText.mockRejectedValue("Window not found");
  await expect(createShareAdapter().share("Lemon chicken")).rejects.toBe("Window not found");
});
