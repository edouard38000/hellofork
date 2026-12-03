// ticket #109: the real ShareAdapter. On the desktop: the shell's clipboard-manager plugin (Copy recipe) and the
// sharekit plugin (Share…, the OS share sheet on macOS and Windows). On the Phone companion: the browser's own
// clipboard and share sheet, where the page may use them (they need a secure page; the companion is plain HTTP on
// the home Wi-Fi, so Copy falls back to the old copy command and Share is hidden when the browser has none).
// Nothing goes to an outside service: the person picks where the text goes.
import type { ShareAdapter } from "../../contract";
import { isTauri } from "../transport";

/** Copy for a page that can't use `navigator.clipboard`: a hidden text box and the copy command. */
function copyWithTextBox(text: string) {
  const box = document.createElement("textarea");
  box.value = text;
  box.setAttribute("readonly", "");
  box.style.position = "fixed";
  box.style.opacity = "0";
  document.body.appendChild(box);
  box.select();
  box.setSelectionRange(0, text.length); // iOS Safari selects nothing with select() alone
  const ok = document.execCommand("copy");
  box.remove();
  if (!ok) throw new Error("This browser can't copy. Select the text and copy it by hand.");
}

export function createShareAdapter(): ShareAdapter {
  return {
    copy: async (text) => {
      if (isTauri()) {
        const { writeText } = await import("@tauri-apps/plugin-clipboard-manager");
        await writeText(text);
        return;
      }
      if (navigator.clipboard && window.isSecureContext) {
        await navigator.clipboard.writeText(text);
        return;
      }
      copyWithTextBox(text);
    },
    share: async (text) => {
      if (isTauri()) {
        const { shareText } = await import("@choochmeque/tauri-plugin-sharekit-api");
        try {
          await shareText(text);
        } catch (e) {
          // The person closed the sheet (sharekit 0.4 reports it): nothing to report.
          if (String(e).includes("Share cancelled")) return;
          throw e;
        }
        return;
      }
      if (typeof navigator.share !== "function") throw new Error("This device has no share sheet.");
      try {
        await navigator.share({ text });
      } catch (e) {
        // The person closed the sheet: nothing to report.
        if (e instanceof DOMException && e.name === "AbortError") return;
        throw e;
      }
    },
    // sharekit opens the sheet on macOS and Windows (the desktop builds); a browser has one when it has
    // `navigator.share`.
    canShare: () => (isTauri() && !/Linux/i.test(navigator.userAgent)) || (typeof navigator !== "undefined" && typeof navigator.share === "function"),
  };
}
