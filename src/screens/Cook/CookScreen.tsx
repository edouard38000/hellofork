// Cook mode (ticket #9): one big step at a time for messy hands, with its short title, that step's ingredients
// (scaled for the people chosen on the Recipe page), its timer, Back / Next (or the arrow keys), and "Mark as
// cooked" at the end. Timers belong to the screen, not the step on show (ticket #59): a running one keeps
// counting on other steps, shows in a bar on every step with its step number, and rings once at zero.
// The screen stays awake while it is open: `recipe.keepAwake` (the `keepawake` crate) on the desktop, the browser's
// Screen Wake Lock where the page has it, NoSleep.js on the Phone companion (`lib/wakeLock`). Lifted from the earlier recipe-video project's Cook screen and
// `lib/cook` (timers found in the step text when the Agent gave none), restyled.
import { useCallback, useEffect, useRef, useState } from "react";
import type { Recipe, RecipeId, Step, WeekId } from "../../contract";
import { isPhone, useAdapters } from "../../adapters";
import {
  clock,
  durationLabel,
  isDone,
  isFlashing,
  isRunning,
  liveTimers,
  newTimer,
  parseDurations,
  pauseTimer,
  resetTimer,
  startTimer,
  tickTimers,
  timeLeft,
  type StepTimer,
  type StepTimers,
} from "../../lib/cook";
import { formatAmount } from "../../lib/format";
import { holdScreenAwake } from "../../lib/wakeLock";
import { goBack, href } from "../../lib/router";
import { Icon } from "../../ui/Icon";
import { ErrorState, Spinner } from "../../ui/components";
import { FoodIcon, StepPicture } from "../../ui/pictures";
import { StarRating } from "../../components/Cookbook/StarRating";
import { ContainsMark, Glyph, RecipeWarnings, StepText, stepIngredients, useRecipe } from "../Recipe/recipeShared";
import "./cook.css";

/** The step's timer in seconds: the Agent's, else the first duration in the text. */
export function stepTimer(step: Step): number | null {
  if (step.timerMinutes && step.timerMinutes > 0) return Math.round(step.timerMinutes * 60);
  return parseDurations(step.text)[0]?.seconds ?? null;
}

/** A step's countdown: start, pause, reset. Its state lives in the screen (`useStepTimers`), so it keeps
 *  running while the cook is on another step. */
function Timer({ timer, now, act }: { timer: StepTimer; now: number; act: TimerActions }) {
  const { seconds } = timer;
  const left = timeLeft(timer, now);
  const running = isRunning(timer);
  const done = isDone(timer);
  const flashing = isFlashing(timer, now);
  return (
    <div
      className={`cook-timer${running ? " cook-timer--running" : ""}${done ? " cook-timer--done" : ""}${flashing ? " is-ringing" : ""}`}
      role="timer"
      aria-label={`Timer ${durationLabel(seconds)}`}
    >
      <Glyph name="timer" size={28} />
      <span className="cook-timer__clock num" aria-live="off">
        {clock(left)}
      </span>
      {running ? (
        <button type="button" className="btn btn--secondary" onClick={() => act.pause(timer)}>
          <Glyph name="pause" size={20} /> Pause
        </button>
      ) : (
        <button type="button" className="btn btn--primary" onClick={() => act.start(timer)}>
          <Glyph name="play" size={20} /> {done ? "Restart" : left < seconds ? "Resume" : `Start ${durationLabel(seconds)} timer`}
        </button>
      )}
      {!running && (done || left < seconds) ? (
        <button type="button" className="btn btn--ghost" onClick={() => act.reset(timer)}>
          {done ? "Dismiss" : "Reset"}
        </button>
      ) : null}
      {done ? <strong className="cook-timer__ring">Time's up</strong> : null}
    </div>
  );
}

/** Running and finished timers, shown on every step with their step number; each one opens its step. */
function TimerBar({ timers, now, onOpen }: { timers: StepTimer[]; now: number; onOpen: (step: number) => void }) {
  if (!timers.length) return null;
  return (
    <div className="cook-timers" role="region" aria-label="Timers">
      {timers.map((t) => (
        <button
          key={t.step}
          type="button"
          className={`cook-timers__item${isDone(t) ? " is-done" : ""}${isFlashing(t, now) ? " is-ringing" : ""}`}
          onClick={() => onOpen(t.step)}
        >
          <Glyph name="timer" size={18} />
          <span>Step {t.step}</span>
          <span className="num">{isDone(t) ? "Time's up" : clock(timeLeft(t, now))}</span>
        </button>
      ))}
    </div>
  );
}

/** One short beep (and a buzz on phones) when a timer finishes. Quiet where the page can't play sound. */
function ring() {
  try {
    const Ctx = window.AudioContext ?? (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
    if (Ctx) {
      const ctx = new Ctx();
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.frequency.value = 880;
      gain.gain.value = 0.2;
      osc.connect(gain).connect(ctx.destination);
      osc.start();
      osc.stop(ctx.currentTime + 0.6);
      osc.onended = () => void ctx.close();
    }
    navigator.vibrate?.([300, 150, 300]);
  } catch {
    // No sound: the timer still flashes.
  }
}

interface TimerActions {
  start: (t: StepTimer) => void;
  pause: (t: StepTimer) => void;
  reset: (t: StepTimer) => void;
}

/** Every step's timer for the whole cook (`lib/cook` step timers), ticking while one runs or flashes. A timer
 *  that reaches zero rings once. */
function useStepTimers() {
  const [timers, setTimers] = useState<StepTimers>({});
  const [now, setNow] = useState(() => Date.now());
  const active = Object.values(timers).some((t) => isRunning(t) || isFlashing(t, now));

  useEffect(() => {
    if (!active) return;
    const tick = setInterval(() => {
      const at = Date.now();
      setNow(at);
      setTimers((ts) => tickTimers(ts, at).timers);
    }, 250);
    return () => clearInterval(tick);
  }, [active]);

  // Ring once for each finish (a timer's `rangAt` is set once per run).
  const heard = useRef(new Set<string>());
  useEffect(() => {
    for (const t of Object.values(timers)) {
      const key = `${t.step}:${t.rangAt}`;
      if (t.rangAt !== null && !heard.current.has(key)) {
        heard.current.add(key);
        ring();
      }
    }
  }, [timers]);

  const update = (t: StepTimer, f: (t: StepTimer, at: number) => StepTimer) => {
    const at = Date.now();
    setNow(at);
    setTimers((ts) => ({ ...ts, [t.step]: f(ts[t.step] ?? t, at) }));
  };
  const act: TimerActions = {
    start: (t) => update(t, startTimer),
    pause: (t) => update(t, pauseTimer),
    reset: (t) => update(t, resetTimer),
  };
  /** The step's timer: the one kept for it, else a fresh one (kept once started). */
  const timerFor = (step: number, seconds: number): StepTimer => timers[step] ?? newTimer(step, seconds);
  return { timers, now, act, timerFor };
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
      <div className="cook-finish__rate">
        <p className="muted">How was it?</p>
        <StarRating recipeId={id} title={recipe.title} size={28} />
      </div>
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
  const timers = useStepTimers();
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
  const seconds = stepTimer(step);
  const openStep = (n: number) => {
    const i = recipe.steps.findIndex((s) => s.index === n);
    if (i >= 0) setIndex(i);
  };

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
      <TimerBar timers={liveTimers(timers.timers)} now={timers.now} onOpen={openStep} />
      {/* The Cookbook's Cook button skips the Recipe page, so the first step says this too. */}
      {index === 0 ? <RecipeWarnings warnings={recipe.warnings} /> : null}

      {finished ? (
        <Finished recipe={recipe} week={week} id={id} />
      ) : (
        <div className="cook-step" key={step.index}>
          <div className="cook-step__main">
            {/* ticket #150: the step's picture, drawn big beside its number; a step without one shows just the number. */}
            <div className="cook-step__head">
              <span className="cook-step__num" aria-hidden>
                {step.index}
              </span>
              <StepPicture picture={step.picture} dish={recipe.picture} className="cook-step__picture" />
            </div>
            {step.title ? <h2 className="cook-step__title">{step.title}</h2> : null}
            <p className="cook-step__text">
              <StepText text={step.text} ingredients={uses} />
            </p>
          </div>
          {uses.length ? (
            <aside className="cook-uses" aria-label="Ingredients for this step">
              <h2>For this step</h2>
              <ul>
                {uses.map((i) => (
                  <li key={i.id}>
                    <FoodIcon name={recipe.ingredientIcons[i.id]} size={32} className="cook-uses__icon" />
                    <span className="num">{formatAmount(i.amount, i.unit)}</span> {i.name}
                    <ContainsMark allergens={i.contains} />
                  </li>
                ))}
              </ul>
            </aside>
          ) : null}
        </div>
      )}

      {/* The step's timer rides in the sticky bar, so it is in view at any window height (ticket #114). */}
      <footer className={`cook-nav${!finished && seconds ? " cook-nav--timer" : ""}`}>
        {!finished && seconds ? <Timer timer={timers.timerFor(step.index, seconds)} now={timers.now} act={timers.act} /> : null}
        <button type="button" className="btn btn--secondary cook-nav__btn cook-nav__back" onClick={() => go(-1)} disabled={index === 0}>
          <Icon name="back" size={24} /> Back
        </button>
        {!finished ? (
          <button type="button" className="btn btn--primary cook-nav__btn cook-nav__next" onClick={() => go(1)}>
            {index === total - 1 ? "Finish" : "Next step"} <Glyph name="next" size={24} />
          </button>
        ) : null}
      </footer>
    </section>
  );
}
