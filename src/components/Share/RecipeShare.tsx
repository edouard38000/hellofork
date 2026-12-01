// Share and print (ticket #109): "Copy recipe", "Share…" and "Print recipe card" for one Recipe, on the Recipe page,
// the Box and the Cookbook. Copy and Share carry the core's Recipe text (`recipe.shareText`) at the servings shown,
// so they match; Print draws the two-page card (PrintCard) for those servings and calls `window.print()`, the
// webview's own print dialog (Save as PDF on Mac and Windows). Nothing leaves the computer unless the person sends it.
import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import type { People, RecipeId, ScaledRecipe } from "../../contract";
import { useAdapters } from "../../adapters";
import { savedPeople } from "../../screens/Recipe/recipeShared";
import { Icon } from "../../ui/Icon";
import { PrintCard } from "./PrintCard";
import "./share.css";

/** Tells every other RecipeShare on the page to drop its card: one card prints at a time. */
const PRINT_EVENT = "hellofork:print-card";

const GLYPHS = {
  share: <path d="M12 15V4M8 8l4-4 4 4M5 12v7a1 1 0 001 1h12a1 1 0 001-1v-7" />,
  print: (
    <>
      <path d="M7 9V4h10v5" />
      <rect x="4" y="9" width="16" height="7" rx="1.5" />
      <path d="M7 14h10v6H7z" />
    </>
  ),
} as const;

function Glyph({ name }: { name: keyof typeof GLYPHS }) {
  return (
    <svg width={18} height={18} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.75} strokeLinecap="round" strokeLinejoin="round" aria-hidden focusable="false">
      {GLYPHS[name]}
    </svg>
  );
}

/** The servings to share at: the page's when given, else the last chosen for this Recipe, else the Plan's, else 2. */
function useServings(recipeId: RecipeId, people: People | undefined): People {
  const { menu } = useAdapters();
  const [plan, setPlan] = useState<People | null>(null);
  useEffect(() => {
    if (people) return;
    let live = true;
    menu.getPlan().then(
      (p) => live && p && setPlan(p.people),
      () => undefined,
    );
    return () => {
      live = false;
    };
  }, [menu, people]);
  return people ?? savedPeople(recipeId) ?? plan ?? 2;
}

/** Waits for the card's pictures (the dish drawing's SVG `<image>` icons and the ingredient icons), so the print
 *  isn't blank. */
async function picturesLoaded(root: HTMLElement | null) {
  if (!root) return;
  const urls = new Set<string>();
  root.querySelectorAll("img").forEach((img) => urls.add(img.src));
  root.querySelectorAll("image").forEach((img) => {
    const href = img.getAttribute("href");
    if (href) urls.add(href);
  });
  await Promise.all(
    Array.from(urls).map((url) => {
      if (typeof Image === "undefined") return undefined;
      const img = new Image();
      img.src = url;
      return typeof img.decode === "function" ? img.decode().catch(() => undefined) : undefined;
    }),
  );
}

export function RecipeShare({
  recipeId,
  title,
  people: shown,
  compact = false,
}: {
  recipeId: RecipeId;
  title: string;
  /** The servings the page shows (the Recipe page's switch, the Box's people). */
  people?: People;
  /** Smaller ghost buttons, for a card in a list (the Box, the Cookbook). */
  compact?: boolean;
}) {
  const { recipe, share } = useAdapters();
  const people = useServings(recipeId, shown);
  const [busy, setBusy] = useState<"copy" | "share" | "print" | null>(null);
  const [note, setNote] = useState<{ text: string; error: boolean } | null>(null);
  const [card, setCard] = useState<{ recipe: ScaledRecipe; n: number } | null>(null);
  const cardRef = useRef<HTMLDivElement | null>(null);
  const me = useRef(Symbol("share"));

  // One card on the page at a time; it goes when the dialog closes or another one prints.
  useEffect(() => {
    const drop = (e: Event) => (e as CustomEvent).detail !== me.current && setCard(null);
    const done = () => setCard(null);
    window.addEventListener(PRINT_EVENT, drop);
    window.addEventListener("afterprint", done);
    // Tauri's macOS print runs the shell's own dialog, which may not send "afterprint": the window getting focus
    // back after it closes takes the card away too.
    window.addEventListener("focus", done);
    return () => {
      window.removeEventListener(PRINT_EVENT, drop);
      window.removeEventListener("afterprint", done);
      window.removeEventListener("focus", done);
    };
  }, []);

  // The card is on the page: print it once its pictures are in. Tauri's macOS `window.print` answers at once
  // (the dialog opens from the shell), so the card stays until "afterprint" or the next print.
  useEffect(() => {
    if (!card) return;
    let live = true;
    document.body.classList.add("printing-card");
    void (async () => {
      await picturesLoaded(cardRef.current);
      if (!live) return;
      try {
        // A promise on macOS (Tauri routes it through `webview|print`), nothing in a browser.
        await Promise.resolve(window.print() as unknown);
      } catch (e) {
        if (live) setNote({ text: e instanceof Error ? e.message : String(e), error: true });
      }
      if (live) setBusy(null);
    })();
    return () => {
      live = false;
      document.body.classList.remove("printing-card");
      setBusy((b) => (b === "print" ? null : b));
    };
  }, [card]);

  const run = async (what: "copy" | "share" | "print", work: () => Promise<string | null>) => {
    setBusy(what);
    setNote(null);
    try {
      const done = await work();
      if (done) setNote({ text: done, error: false });
      if (what !== "print") setBusy(null);
    } catch (e) {
      setNote({ text: e instanceof Error ? e.message : String(e), error: true });
      setBusy(null);
    }
  };

  const copy = () =>
    run("copy", async () => {
      await share.copy(await recipe.shareText(recipeId, people));
      return "Recipe copied";
    });
  const shareIt = () =>
    run("share", async () => {
      await share.share(await recipe.shareText(recipeId, people));
      return null;
    });
  const print = () =>
    run("print", async () => {
      const scaled = await recipe.scale(recipeId, people);
      window.dispatchEvent(new CustomEvent(PRINT_EVENT, { detail: me.current }));
      setCard((c) => ({ recipe: scaled, n: (c?.n ?? 0) + 1 }));
      return null;
    });

  const cls = compact ? "btn btn--ghost share-btn share-btn--compact" : "btn btn--secondary share-btn";
  const label = (verb: string) => (compact ? `${verb} ${title}` : undefined);
  return (
    <div className={`share${compact ? " share--compact" : ""}`} role="group" aria-label={`Share or print ${title}`}>
      <button type="button" className={cls} disabled={busy !== null} onClick={copy} aria-label={label("Copy recipe:")}>
        <Icon name="copy" size={18} /> Copy recipe
      </button>
      {share.canShare() ? (
        <button type="button" className={cls} disabled={busy !== null} onClick={shareIt} aria-label={label("Share")}>
          <Glyph name="share" /> Share…
        </button>
      ) : null}
      <button type="button" className={cls} disabled={busy !== null} onClick={print} aria-label={label("Print recipe card:")}>
        <Glyph name="print" /> Print recipe card
      </button>
      <span className={`share__note${note?.error ? " share__note--error" : ""}`} aria-live="polite">
        {note?.text ?? ""}
      </span>
      {card
        ? createPortal(
            <div className="print-root" ref={cardRef} key={card.n}>
              <PrintCard recipe={card.recipe} />
            </div>,
            document.body,
          )
        : null}
    </div>
  );
}
