// Cook mode (ticket #9): one big step at a time for messy hands, with that step's ingredients (scaled for the
// people chosen on the Recipe page), its timer, Back / Next (or the arrow keys), and "Mark as cooked" at the
// end. The screen stays awake while it is open: `recipe.keepAwake` (the `keepawake` crate) on the desktop, the
// browser's Screen Wake Lock where the page has it, NoSleep.js on the Phone companion (`lib/wakeLock`). Lifted from the earlier recipe-video project's Cook screen and
// `lib/cook` (timers found in the step text when the Agent gave none), restyled.
import { useCallback, useEffect, useRef, useState } from "react";
import type { Recipe, RecipeId, Step, WeekId } from "../../contract";
import { isPhone, useAdapters } from "../../adapters";
import { clock, durationLabel, parseDurations } from "../../lib/cook";
import { formatAmount } from "../../lib/format";
import { holdScreenAwake } from "../../lib/wakeLock";
import { goBack, href } from "../../lib/router";
import { Icon } from "../../ui/Icon";
import { ErrorState, Spinner } from "../../ui/components";
import { Glyph, StepText, stepIngredients, useRecipe } from "../Recipe/recipeShared";
import "./cook.css";

/** The step's timer in seconds: the Agent's, else the first duration in the text. */
export function stepTimer(step: Step): number | null {
  if (step.timerMinutes && step.timerMinutes > 0) return Math.round(step.timerMinutes * 60);
  return parseDurations(step.text)[0]?.seconds ?? null;
}

/** A countdown for one step: start, pause, reset; rings (flashes) at zero. */
function Timer({ seconds }: { seconds: number }) {
  const [left, setLeft] = useState(seconds);
  const [running, setRunning] = useState(false);
  const endsAt = useRef<number | null>(null);

  useEffect(() => {
    if (!running) return;
    const tick = setInterval(() => {
      const remaining = Math.max(0, ((endsAt.current ?? Date.now()) - Date.now()) / 1000);
      setLeft(remaining);
      if (remaining <= 0) setRunning(false);
    }, 250);
    return () => clearInterval(tick);
  }, [running]);

  const start = () => {
    const from = left > 0 ? left : seconds;
    endsAt.current = Date.now() + from * 1000;
    setLeft(from);
    setRunning(true);
  };
  const done = left <= 0;
  return (
    <div className={`cook-timer${running ? " cook-timer--running" : ""}${done ? " cook-timer--done" : ""}`} role="timer" aria-label={`Timer ${durationLabel(seconds)}`}>
      <Glyph name="timer" size={28} />
      <span className="cook-timer__clock num" aria-live="off">
        {clock(left)}
      </span>
      {running ? (
        <button type="button" className="btn btn--secondary" onClick={() => setRunning(false)}>
          <Glyph name="pause" size={20} /> Pause
        </button>
      ) : (
        <button type="button" className="btn btn--primary" onClick={start}>
          <Glyph name="play" size={20} /> {done ? "Restart" : left < seconds ? "Resume" : `Start ${durationLabel(seconds)} timer`}
        </button>
      )}
      {!running && left < seconds && !done ? (
        <button type="button" className="btn btn--ghost" onClick={() => setLeft(seconds)}>
          Reset
        </button>
      ) : null}
      {done ? <strong className="cook-timer__ring">Time's up</strong> : null}
    </div>
  );
}

/** keepAwake calls one after another, so a quick open-close (or React's dev double mount) can't land out of order. */
let awakeQueue: Promise<unknown> = Promise.resolve();
function queueAwake(call: () => Promise<void>) {
  awakeQueue = awakeQueue.then(call).catch(() => undefined);
}

/** Keeps the screen awake while mounted: the core on the desktop (`recipe.keepAwake` is desktop-only), and the
 *  page itself everywhere (Screen Wake Lock, or NoSleep.js on the phone's plain-HTTP page). */
function useKeepAwake() {
  const { recipe } = useAdapters();
  useEffect(() => {
    const desktop = !isPhone();
    if (desktop) queueAwake(() => recipe.keepAwake(true));
    // On the desktop the core holds the keep-awake; the page adds NoSleep.js only on the phone.
    const release = holdScreenAwake({ noSleep: !desktop });
    return () => {
      if (desktop) queueAwake(() => recipe.keepAwake(false));
      release();
    };
  }, [recipe]);
}

function Finished({ recipe, week, id }: { recipe: Recipe; week?: WeekId; id: RecipeId }) {
  const { recipe: api, menu } = useAdapters();
  const [state, setState] = useState<"idle" | "saving" | "saved" | "error">("idle");
  const mark = async () => {
    setState("saving");
    try {
      // The week the card is on: the route's, else the first open week whose Menu has it.
      let w = week;
      if (!w) {
        for (const x of await menu.listWeeks()) {
          if ((await menu.getMenu(x.id)).cards.some((c) => c.id === id)) {
            w = x.id;
            break;
          }
        }
      }
      if (!w) throw new Error("no week");
      await api.markCooked(id, w, true);
      setState("saved");
    } catch {
      setState("error");
    }
  };
  return (
    <div className="cook-finish">
      <h2>Enjoy your {recipe.title}!</h2>
      {state === "saved" ? (
        <p className="notice notice--ok" role="status">
          <Icon name="check" /> Marked as cooked. It shows in Past weeks once this week is over.
        </p>
      ) : (
        <button type="button" className="btn btn--primary cook-finish__btn" onClick={mark} disabled={state === "saving"}>
          <Icon name="check" size={22} /> Mark as cooked
        </button>
      )}
      {state === "error" ? <p className="notice notice--danger">Couldn't save that. Try again.</p> : null}
      <a className="btn btn--ghost" href={href({ screen: "recipe", id, ...(week ? { week } : {}) })}>
        Back to the recipe
      </a>
    </div>
  );
}

export function CookScreen({ id, week }: { id: RecipeId; week?: WeekId }) {
  const state = useRecipe(id, week);
  const [index, setIndex] = useState(0);
  useKeepAwake();
  const recipe = state.recipe;
  const total = recipe?.steps.length ?? 0;
  const finished = index >= total && total > 0;

  const go = useCallback((delta: number) => setIndex((i) => Math.min(Math.max(0, i + delta), total)), [total]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "ArrowRight") go(1);
      if (e.key === "ArrowLeft") go(-1);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [go]);

  if (state.error) return <ErrorState message={state.error} />;
  if (!recipe && state.writing)
    return (
      <section className="cook-finish">
        <h2>{state.card?.title ?? "This recipe"} isn't written yet</h2>
        <a className="btn btn--primary" href={href({ screen: "recipe", id, ...(week ? { week } : {}) })}>
          Back to the recipe
        </a>
      </section>
    );
  if (!recipe) return <Spinner label="Loading the recipe" />;

  const step = recipe.steps[Math.min(index, total - 1)];
  const uses = stepIngredients(recipe, step.ingredientIds);
  const timer = stepTimer(step);

  return (
    <section className="cook" aria-label="Cook mode">
      <header className="cook-bar">
        <button type="button" className="btn btn--ghost cook-bar__close" onClick={() => goBack({ screen: "recipe", id, ...(week ? { week } : {}) })}>
          <Icon name="close" size={24} /> Close
        </button>
        <div className="cook-bar__title">
          <strong>{recipe.title}</strong>
          <span className="muted">
            {state.people} servings · screen stays on
          </span>
        </div>
        <span className="cook-bar__count num" aria-live="polite">
          {finished ? "Done" : `Step ${index + 1} of ${total}`}
        </span>
      </header>
      <div className="cook-progress" aria-hidden>
        {recipe.steps.map((s, i) => (
          <span key={s.index} className={i < index ? "is-done" : i === index ? "is-now" : ""} />
        ))}
      </div>

      {finished ? (
        <Finished recipe={recipe} week={week} id={id} />
      ) : (
        <div className="cook-step" key={step.index}>
          <div className="cook-step__main">
            <span className="cook-step__num" aria-hidden>
              {step.index}
            </span>
            <p className="cook-step__text">
              <StepText text={step.text} ingredients={uses} />
            </p>
            {timer ? <Timer key={step.index} seconds={timer} /> : null}
          </div>
          {uses.length ? (
            <aside className="cook-uses" aria-label="Ingredients for this step">
              <h2>For this step</h2>
              <ul>
                {uses.map((i) => (
                  <li key={i.id}>
                    <span className="num">{formatAmount(i.amount, i.unit)}</span> {i.name}
                  </li>
                ))}
              </ul>
            </aside>
          ) : null}
        </div>
      )}

      <footer className="cook-nav">
        <button type="button" className="btn btn--secondary cook-nav__btn" onClick={() => go(-1)} disabled={index === 0}>
          <Icon name="back" size={24} /> Back
        </button>
        {!finished ? (
          <button type="button" className="btn btn--primary cook-nav__btn" onClick={() => go(1)}>
            {index === total - 1 ? "Finish" : "Next step"} <Glyph name="next" size={24} />
          </button>
        ) : null}
      </footer>
    </section>
  );
}
