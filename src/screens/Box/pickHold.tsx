// The hold on the Order while a picked Recipe isn't in the Box yet (ticket #52, B4/B5). Shared by the Box and the
// Order screen, so both say the same thing however they are reached: picks still being written (the screen polls
// until they join the Box) and picks whose Recipe failed (with "Try again", which asks the Agent to write it again).
// The core refuses the Order too (order.start); this keeps the screens from offering it.
import { useEffect, useRef, useState } from "react";
import type { Menu, RecipeId, RecipeStatus, WeekId } from "../../contract";
import { useAdapters } from "../../adapters";
import { href } from "../../lib/router";
import { ErrorState, Spinner, useAsync } from "../../ui/components";
import "./pickHold.css";

const WRITING_POLL_MS = 4000;
/** How long a pick "Try again" started still counts as being written while the Menu says it failed: the core
 *  marks the card "writing" a moment after recipe.write answers, and may fail it again before a poll sees that. */
const RETRY_GRACE_MS = 60_000;

type MenuInfo = { titles: Map<RecipeId, string>; status: Map<RecipeId, RecipeStatus>; picks: RecipeId[] };

const toInfo = (m: Menu): MenuInfo => ({
  titles: new Map(m.cards.map((c) => [c.id, c.title])),
  status: new Map(m.cards.map((c) => [c.id, c.recipeStatus])),
  picks: m.picks,
});

export type PickHold = {
  /** Both the Menu and the Box's Recipes are known, so `writing` and `failed` are the whole story. */
  ready: boolean;
  /** The Menu couldn't be read. */
  error: string | null;
  reload: () => void;
  /** Card titles by Recipe id, for naming lines and picks. */
  titles: Map<RecipeId, string>;
  /** Picks not in the Box yet whose Recipe is being written (or written again after "Try again"). */
  writing: RecipeId[];
  /** Picks not in the Box whose Recipe failed. */
  failed: RecipeId[];
  /** True while any pick is missing from the Box, or while that isn't known yet: no Order then. */
  held: boolean;
  /** Ask the Agent to write a failed pick's Recipe again (recipe.write). */
  retry: (id: RecipeId) => void;
  retryError: string | null;
};

/**
 * Which picks of `week` are missing from the Box (whose Recipes are `boxRecipeIds`), and why. While one is being
 * written it polls the Menu every few seconds and calls `refreshBox`, so the caller reloads its Box too.
 */
export function usePickHold(week: WeekId, boxRecipeIds: RecipeId[] | undefined, refreshBox: () => void): PickHold {
  const { menu, recipe } = useAdapters();
  const info = useAsync(() => menu.getMenu(week).then(toInfo), [week]);
  // Picks "Try again" started, with when: they count as being written until the Menu stops saying "failed".
  const [retrying, setRetrying] = useState<ReadonlyMap<RecipeId, number>>(new Map());
  const [retryError, setRetryError] = useState<string | null>(null);
  const alive = useRef(true);
  useEffect(() => {
    alive.current = true;
    return () => void (alive.current = false);
  }, []);
  const refresh = useRef(refreshBox);
  refresh.current = refreshBox;

  const data = info.data;
  const ready = !!data && !!boxRecipeIds;
  const missing = ready ? data.picks.filter((id) => !boxRecipeIds.includes(id)) : [];
  const now = Date.now();
  const isFailed = (id: RecipeId) => data?.status.get(id) === "failed" && !(now - (retrying.get(id) ?? -Infinity) < RETRY_GRACE_MS);
  const failed = missing.filter(isFailed);
  const writing = missing.filter((id) => !isFailed(id));

  const { setData } = info;
  const drop = (id: RecipeId) =>
    setRetrying((m) => {
      if (!m.has(id)) return m;
      const next = new Map(m);
      next.delete(id);
      return next;
    });
  // Once the Menu shows a retried pick as anything but "failed", the Menu tells its story again.
  useEffect(() => {
    if (data) for (const id of retrying.keys()) if (data.status.get(id) !== "failed") drop(id);
  }, [data, retrying]);
  const pollMenu = () =>
    menu.getMenu(week).then(
      (m) => alive.current && setData(toInfo(m)),
      () => {},
    );
  useEffect(() => {
    if (!writing.length) return;
    const t = setInterval(() => {
      refresh.current();
      void pollMenu();
    }, WRITING_POLL_MS);
    return () => clearInterval(t);
  }, [writing.length, week, menu, setData]);

  const retry = (id: RecipeId) => {
    setRetryError(null);
    setRetrying((m) => new Map(m).set(id, Date.now()));
    recipe.write(id).then(
      () => {
        if (!alive.current) return;
        refresh.current();
        void pollMenu();
      },
      (e: unknown) => {
        if (!alive.current) return;
        drop(id);
        setRetryError(e instanceof Error ? e.message : String(e));
      },
    );
  };

  return {
    ready,
    error: info.error,
    reload: info.reload,
    titles: data?.titles ?? new Map(),
    writing,
    failed,
    held: !ready || missing.length > 0,
    retry,
    retryError,
  };
}

const recipes = (n: number) => (n === 1 ? "1 picked recipe" : `${n} picked recipes`);

/** The waiting text for picks still being written, and each failed pick with its "Try again". */
export function PickHoldNotice({ hold, week }: { hold: PickHold; week: WeekId }) {
  const w = hold.writing.length;
  const f = hold.failed.length;
  return (
    <>
      {hold.error ? <ErrorState message={`Can't check your picked recipes: ${hold.error}`} onRetry={hold.reload} /> : null}
      {w ? (
        <p className="notice hold__writing" role="status">
          <Spinner /> {w === 1 ? "1 picked recipe is" : `${w} picked recipes are`} still being written. {w === 1 ? "Its" : "Their"} ingredients join your box when {w === 1 ? "it's" : "they're"} ready.
        </p>
      ) : null}
      {f ? (
        <div className="notice notice--warn hold__failed" role="alert">
          <div className="notice__body">
            <p>
              {recipes(f)} couldn't be written, so {f === 1 ? "its" : "their"} ingredients aren't in your box. Try again, or swap {f === 1 ? "it" : "them"} on the{" "}
              <a href={href({ screen: "menu", week })}>Menu</a>.
            </p>
            <ul className="hold__failed-list">
              {hold.failed.map((id) => {
                const title = hold.titles.get(id) ?? "A picked recipe";
                return (
                  <li key={id} className="hold__failed-pick">
                    <span>{title}</span>
                    <button type="button" className="btn btn--secondary" aria-label={`Try again: ${title}`} onClick={() => hold.retry(id)}>
                      Try again
                    </button>
                  </li>
                );
              })}
            </ul>
          </div>
        </div>
      ) : null}
      {hold.retryError ? (
        <p className="notice notice--danger" role="alert">
          Couldn't start writing it again: {hold.retryError}
        </p>
      ) : null}
    </>
  );
}
