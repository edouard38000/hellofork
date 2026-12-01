// The Plan picker (tickets #8, #58): one question per step, a progress bar and sticky Back / Next. The step lives in
// the hash by name (#/plan?step=diet; old numbered links still open their step, #142); the answers live in session storage until the Plan is saved, so Back, Next and a reload
// keep them and nothing reaches the core before Save. Saving the Plan (menu.savePlan) goes to the Menu, where the
// Agent writes the week from it.
import { useEffect, useRef, useState, type ReactNode, type RefObject } from "react";
import {
  ALLERGENS,
  CUISINES,
  DIETS,
  DISH_TYPES,
  GOALS,
  MAX_GOALS,
  NUTRITION_GOALS,
  PEOPLE,
  PREFERENCES,
  PROTEINS,
  RECIPES_PER_WEEK,
  proteinsFor,
  type Allergen,
  type Diet,
  type Goal,
  type NutritionGoal,
  type People,
  type Plan,
  type Preference,
  type Taste,
  type Tastes,
} from "../../contract";
import { useAdapters } from "../../adapters";
import { PRICE_SOURCE, REAL_TOTAL_NOTE, weekLabel } from "../../lib/price";
import { goToStep, navigate, parseStep, stepHref, useStep } from "../../lib/router";
import { Icon } from "../../ui/Icon";
import { ErrorState, Spinner, useAsync } from "../../ui/components";
import "./plan.css";

export const MAX_PREFERENCES = 6;

const DEFAULT_PLAN: Plan = {
  preferences: ["meat_and_veggies"],
  people: 2,
  recipesPerWeek: 3,
  avoidAllergens: [],
  avoidIngredients: [],
  notes: "",
  diet: null,
  tastes: { likes: [], dislikes: [] },
  goals: [],
  nutritionGoals: [],
};

/** The steps in order, after a meal-kit service's: goals and their reassurance after the household size, nutrition goals
 *  after the avoid step (#106). The URL names the step (#/plan?step=diet, ticket #142); its number is the index + 1. */
export const STEPS = ["preferences", "size", "goals", "goals_reassurance", "diet", "avoid", "nutrition_goals", "cuisines", "proteins", "dish_types", "summary"] as const;
type StepId = (typeof STEPS)[number];
export const SUMMARY_STEP = STEPS.length;
const stepOf = (id: StepId) => STEPS.indexOf(id) + 1;

/** The 8 steps before goals came in (#106): an old link numbers its step against these (#142). */
const NUMBERED_STEPS: readonly StepId[] = ["preferences", "size", "diet", "avoid", "cuisines", "proteins", "dish_types", "summary"];

/** The URL's step parameter as a step number: a step's name, or an old link's number. 1 to 8 are read against the
 *  8-step picker most such links were written for (#/plan?step=3 is still the diet step); 9 to 11 can only come from
 *  the 11-step picker of #106, so they keep that meaning; past that, the summary. Null when it names none. */
export function stepFromParam(raw: string | null): number | null {
  if (raw === null) return null;
  const named = (STEPS as readonly string[]).indexOf(raw);
  if (named >= 0) return named + 1;
  if (!/^\d+$/.test(raw) || Number(raw) < 1) return null;
  const n = Number(raw);
  if (n > NUMBERED_STEPS.length) return Math.min(n, SUMMARY_STEP);
  return stepOf(NUMBERED_STEPS[n - 1]);
}

/** Go to step `n` (1-based) by its name. */
const goTo = (n: number, opts?: { replace?: boolean }) => goToStep(STEPS[Math.min(Math.max(n, 1), SUMMARY_STEP) - 1], opts);

/** Quick chips on the avoid step: common dislikes that fill the dislike list (HelloFork's own pick). */
export const QUICK_DISLIKES: readonly string[] = ["Pork", "Beef", "Mushrooms", "Cilantro", "Olives", "Onions", "Spicy food", "Coconut"];

/** "cilantro, pork , no mushrooms" → ["cilantro", "pork", "no mushrooms"]. */
export function splitAvoid(text: string): string[] {
  return text
    .split(/[,\n]/)
    .map((s) => s.trim())
    .filter(Boolean);
}

/** The limit message on the goals steps, shown when a 4th is tapped (#106). */
export function limitMessage(what: "goals" | "nutrition goals"): string {
  return `You can pick up to ${MAX_GOALS} ${what}. Unpick one to choose another.`;
}

function toggle<T>(list: T[], item: T, max = Infinity): T[] {
  if (list.includes(item)) return list.filter((x) => x !== item);
  return list.length >= max ? list : [...list, item];
}

// ---------------------------------------------------------------- the draft (answers before Save)

/** What the picker holds between steps: the Plan so far, the dislike field as typed, and "nothing to avoid". */
interface Draft {
  plan: Plan;
  avoidText: string;
  nothingToAvoid: boolean;
  /** No Plan saved yet. */
  first: boolean;
}

export const DRAFT_KEY = "hellofork.plan-draft";

function readDraft(): Draft | null {
  try {
    const raw = sessionStorage.getItem(DRAFT_KEY);
    const d = raw ? (JSON.parse(raw) as Partial<Draft>) : null;
    // A draft from an older build (another shape) is dropped rather than trusted.
    const ok =
      d?.plan &&
      Array.isArray(d.plan.preferences) &&
      Array.isArray(d.plan.tastes?.likes) &&
      Array.isArray(d.plan.tastes?.dislikes) &&
      (d.plan.goals === undefined || Array.isArray(d.plan.goals)) &&
      (d.plan.nutritionGoals === undefined || Array.isArray(d.plan.nutritionGoals)) &&
      typeof d.avoidText === "string";
    if (!ok) return null;
    // A draft from before goals (#106) keeps its answers, with no goals picked yet.
    return { ...(d as Draft), plan: { ...d.plan!, goals: d.plan!.goals ?? [], nutritionGoals: d.plan!.nutritionGoals ?? [] } } as Draft;
  } catch {
    return null;
  }
}

function writeDraft(d: Draft) {
  try {
    sessionStorage.setItem(DRAFT_KEY, JSON.stringify(d));
  } catch {
    // Storage off (private window): the answers still hold for this visit.
  }
}

function clearDraft() {
  try {
    sessionStorage.removeItem(DRAFT_KEY);
  } catch {
    // Nothing to clear.
  }
}

function draftFrom(saved: Plan | null): Draft {
  const plan = saved ?? DEFAULT_PLAN;
  return {
    plan,
    avoidText: plan.avoidIngredients.join(", "),
    nothingToAvoid: saved !== null && plan.avoidAllergens.length === 0 && plan.avoidIngredients.length === 0,
    first: saved === null,
  };
}

// ---------------------------------------------------------------- tastes

type TasteKind = Taste["kind"];
type TasteState = "like" | "dislike" | null;

const sameTaste = (a: Taste, b: Taste) => a.kind === b.kind && a.option === b.option;

function tasteState(tastes: Tastes, t: Taste): TasteState {
  if (tastes.likes.some((x) => sameTaste(x, t))) return "like";
  if (tastes.dislikes.some((x) => sameTaste(x, t))) return "dislike";
  return null;
}

/** Tap like or dislike: the other one goes, tapping the active one returns to neutral. */
export function setTaste(tastes: Tastes, t: Taste, tapped: "like" | "dislike"): Tastes {
  const next = tasteState(tastes, t) === tapped ? null : tapped;
  const likes = tastes.likes.filter((x) => !sameTaste(x, t));
  const dislikes = tastes.dislikes.filter((x) => !sameTaste(x, t));
  if (next === "like") likes.push(t);
  if (next === "dislike") dislikes.push(t);
  return { likes, dislikes };
}

/** Drop protein tastes the diet no longer offers (the core rejects them). */
function fitDiet(tastes: Tastes, diet: Diet | null): Tastes {
  const offered = new Set<string>(proteinsFor(diet));
  const keep = (t: Taste) => t.kind !== "protein" || offered.has(t.option);
  return { likes: tastes.likes.filter(keep), dislikes: tastes.dislikes.filter(keep) };
}

const TAP_HINT = "Like the ones you want more of, dislike the ones to leave out. Tap again to undo.";

/** The proteins step's lead for each diet: a sentence of its own, never the diet's label pasted into one (#101). */
const PROTEINS_LEAD: Record<Diet, string> = {
  everything: "Every protein is on your Plan.",
  flexitarian: "Your flexitarian Plan cooks mostly plant proteins, with meat or fish now and then.",
  pescatarian: "The fish, seafood and plant proteins your pescatarian Plan cooks with.",
  vegetarian: "The plant proteins your vegetarian Plan cooks with.",
};

export function proteinsLead(diet: Diet | null): string {
  return diet ? `${PROTEINS_LEAD[diet]} ${TAP_HINT}` : TAP_HINT;
}

function tasteLabel(t: Taste): string {
  const list: readonly { id: string; label: string }[] = t.kind === "cuisine" ? CUISINES : t.kind === "protein" ? PROTEINS : DISH_TYPES;
  return list.find((x) => x.id === t.option)?.label ?? t.option;
}

// ---------------------------------------------------------------- small parts

function Segmented<T extends number>({ label, options, value, onChange }: { label: string; options: readonly T[]; value: T; onChange: (v: T) => void }) {
  return (
    <div className="seg" role="radiogroup" aria-label={label}>
      {options.map((o) => (
        <button key={o} type="button" role="radio" aria-checked={o === value} className="seg__opt" onClick={() => onChange(o)}>
          {o}
        </button>
      ))}
    </div>
  );
}

function TasteList({ kind, label, items, tastes, onChange }: { kind: TasteKind; label: string; items: readonly { id: string; label: string }[]; tastes: Tastes; onChange: (t: Tastes) => void }) {
  return (
    <ul className="tastes" aria-label={label}>
      {items.map((item) => {
        const t = { kind, option: item.id } as Taste;
        const state = tasteState(tastes, t);
        return (
          <li key={item.id} className="taste" data-state={state ?? "neutral"}>
            <span className="taste__label">{item.label}</span>
            <span className="taste__btns">
              <button type="button" className="taste__btn taste__btn--like" aria-pressed={state === "like"} aria-label={`Like ${item.label}`} onClick={() => onChange(setTaste(tastes, t, "like"))}>
                <Icon name="check" size={18} /> Like
              </button>
              <button type="button" className="taste__btn taste__btn--dislike" aria-pressed={state === "dislike"} aria-label={`Dislike ${item.label}`} onClick={() => onChange(setTaste(tastes, t, "dislike"))}>
                <Icon name="close" size={18} /> Dislike
              </button>
            </span>
          </li>
        );
      })}
    </ul>
  );
}

function Question({ title, lead, titleRef, children }: { title: string; lead: string; titleRef: RefObject<HTMLHeadingElement | null>; children: ReactNode }) {
  return (
    <section className="plan__step" aria-labelledby="plan-q">
      <header className="plan__head">
        <h1 id="plan-q" ref={titleRef} tabIndex={-1}>
          {title}
        </h1>
        <p className="plan__lead">{lead}</p>
      </header>
      {children}
    </section>
  );
}

/** The limit message's live region: always in the page so screen readers hear it when it fills. */
function LimitNote({ message, tap }: { message: string | null; tap: number }) {
  // A new span per refused tap, inside a region that never leaves the page, so each refusal is announced again.
  return (
    <p className={message ? "plan__limit" : "plan__limit plan__limit--empty"} role="status" aria-live="polite">
      {message ? <span key={tap}>{message}</span> : null}
    </p>
  );
}

function Fact({ term, value, edit }: { term: string; value: string; edit?: StepId }) {
  return (
    <div>
      <dt>{term}</dt>
      <dd>
        {value}
        {edit ? (
          <a className="plan__edit" href={stepHref(edit)} aria-label={`Change ${term.toLowerCase()}`}>
            Change
          </a>
        ) : null}
      </dd>
    </div>
  );
}

// ---------------------------------------------------------------- the picker

interface Summary {
  meals: string;
  servings: number;
  preferences: string;
  goals: string;
  nutritionGoals: string;
  diet: string;
  likes: string;
  dislikes: string;
  avoid: string;
}

function summarize(d: Draft): Summary {
  const p = d.plan;
  const join = (xs: string[], none: string) => xs.join(", ") || none;
  return {
    meals: `${p.recipesPerWeek} meals for ${p.people} people per week`,
    servings: p.people * p.recipesPerWeek,
    preferences: join(
      p.preferences.map((id) => PREFERENCES.find((x) => x.id === id)?.label ?? id),
      "None yet",
    ),
    goals: join(
      p.goals.map((id) => GOALS.find((x) => x.id === id)?.label ?? id),
      "None",
    ),
    nutritionGoals: join(
      p.nutritionGoals.map((id) => NUTRITION_GOALS.find((x) => x.id === id)?.label ?? id),
      "None",
    ),
    diet: DIETS.find((x) => x.id === p.diet)?.label ?? "Not set",
    likes: join(p.tastes.likes.map(tasteLabel), "None"),
    dislikes: join(p.tastes.dislikes.map(tasteLabel), "None"),
    avoid: join([...p.avoidAllergens.map((a) => ALLERGENS.find((x) => x.id === a)?.label ?? a), ...splitAvoid(d.avoidText)], "Nothing"),
  };
}

function PlanSteps({ initial }: { initial: Draft }) {
  const { menu } = useAdapters();
  const [draft, setDraft] = useState<Draft>(initial);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // The goals steps' limit message: which step's 4th pick was refused (#106).
  const [limit, setLimitWhat] = useState<"goals" | "nutrition goals" | null>(null);
  const [limitTap, setLimitTap] = useState(0);
  const setLimit = (what: "goals" | "nutrition goals" | null) => {
    setLimitWhat(what);
    if (what) setLimitTap((n) => n + 1);
  };
  const rawStep = useStep();
  const urlStep = stepFromParam(rawStep);
  const step = Math.min(Math.max(urlStep ?? 1, 1), SUMMARY_STEP);
  const id: StepId = STEPS[step - 1];
  const { plan, avoidText, nothingToAvoid } = draft;

  const titleRef = useRef<HTMLHeadingElement>(null);
  const firstStep = useRef(true);

  useEffect(() => writeDraft(draft), [draft]);
  // A new step starts at the top, and screen readers land on its question (not on the first render).
  useEffect(() => {
    setLimit(null);
    window.scrollTo(0, 0);
    if (firstStep.current) firstStep.current = false;
    else titleRef.current?.focus({ preventScroll: true });
  }, [step]);
  // The "Your plan" nav link drops the step: put it back (summary when editing) instead of losing the draft on reload.
  useEffect(() => {
    // Only while the hash is still the picker: Save moves on to the Menu, which has no step either.
    if (urlStep === null && location.hash.split("?")[0] === "#/plan") goTo(draft.first ? 1 : SUMMARY_STEP, { replace: true });
  }, [urlStep, draft.first]);
  // An old numbered link (#142) is rewritten to its step's name, so Back, Next and a reload keep the same step.
  useEffect(() => {
    if (urlStep !== null && rawStep !== STEPS[step - 1]) goTo(step, { replace: true });
  }, [rawStep, urlStep, step]);

  const set = (patch: Partial<Plan>) => setDraft((d) => ({ ...d, plan: { ...d.plan, ...patch } }));
  const valid = plan.preferences.length > 0;
  const full = plan.preferences.length >= MAX_PREFERENCES;
  const sum = summarize(draft);
  // Ticket #107: the plan size's typical week as a Price estimate (the core's bundled prices, no Agent).
  const price = useAsync(() => menu.priceEstimate(plan.people, plan.recipesPerWeek), [menu, plan.people, plan.recipesPerWeek]);
  const priceText = price.data ? weekLabel(price.data) : null;
  const priceNote = priceText ? (
    <p className="muted plan__price-note">
      {PRICE_SOURCE} {REAL_TOTAL_NOTE}
    </p>
  ) : null;

  async function save() {
    if (!valid) return;
    setSaving(true);
    setError(null);
    try {
      await menu.savePlan({ ...plan, avoidIngredients: splitAvoid(avoidText), notes: plan.notes.trim() });
      clearDraft();
      navigate({ screen: "menu" });
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      setSaving(false);
    }
  }

  // ----- avoid step: allergens, quick dislikes and the free text are exclusive with "nothing to avoid".
  const typed = splitAvoid(avoidText);
  const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();
  const toggleAllergen = (a: Allergen) => setDraft((d) => ({ ...d, nothingToAvoid: false, plan: { ...d.plan, avoidAllergens: toggle(d.plan.avoidAllergens, a) } }));
  const toggleDislike = (word: string) =>
    setDraft((d) => {
      const list = splitAvoid(d.avoidText);
      const next = list.some((t) => same(t, word)) ? list.filter((t) => !same(t, word)) : [...list, word.toLowerCase()];
      return { ...d, nothingToAvoid: false, avoidText: next.join(", ") };
    });
  const typeDislikes = (text: string) => setDraft((d) => ({ ...d, avoidText: text, nothingToAvoid: d.nothingToAvoid && splitAvoid(text).length === 0 }));
  const pickNothing = () =>
    setDraft((d) => (d.nothingToAvoid ? { ...d, nothingToAvoid: false } : { ...d, nothingToAvoid: true, avoidText: "", plan: { ...d.plan, avoidAllergens: [] } }));

  // ----- diet: one pick, another replaces it, tapping it again clears it; proteins it rules out leave the tastes.
  const pickDiet = (diet: Diet) =>
    setDraft((d) => {
      const next = d.plan.diet === diet ? null : diet;
      return { ...d, plan: { ...d.plan, diet: next, tastes: fitDiet(d.plan.tastes, next) } };
    });
  const setTastes = (tastes: Tastes) => set({ tastes });

  // ----- goals and nutrition goals: up to 3 each; a 4th tap shows the limit message and changes nothing.
  const pickGoal = (g: Goal) => {
    if (!plan.goals.includes(g) && plan.goals.length >= MAX_GOALS) return setLimit("goals");
    setLimit(null);
    set({ goals: toggle(plan.goals, g) });
  };
  const pickNutritionGoal = (g: NutritionGoal) => {
    if (!plan.nutritionGoals.includes(g) && plan.nutritionGoals.length >= MAX_GOALS) return setLimit("nutrition goals");
    setLimit(null);
    set({ nutritionGoals: toggle(plan.nutritionGoals, g) });
  };
  // With no goals picked, the reassurance screen has nothing to say: Skip and Back pass it by.
  const noGoals = plan.goals.length === 0;
  const next = id === "goals" && noGoals ? step + 2 : step + 1;
  const back = id === "diet" && noGoals ? step - 2 : step - 1;
  const offered = new Set<string>(proteinsFor(plan.diet));
  const hasTaste = (kind: TasteKind) => [...plan.tastes.likes, ...plan.tastes.dislikes].some((t) => t.kind === kind);

  // The step's answer, to say "Skip" on an optional step with none.
  const answered: Record<StepId, boolean> = {
    preferences: true, // required, so never "Skip": Next stays disabled until one is picked
    size: true,
    goals: !noGoals,
    goals_reassurance: true,
    diet: plan.diet !== null,
    avoid: nothingToAvoid || plan.avoidAllergens.length > 0 || typed.length > 0 || plan.notes.trim() !== "",
    nutrition_goals: plan.nutritionGoals.length > 0,
    cuisines: hasTaste("cuisine"),
    proteins: hasTaste("protein"),
    dish_types: hasTaste("dish_type"),
    summary: true,
  };

  let body: ReactNode;
  switch (id) {
    case "preferences":
      body = (
        <Question titleRef={titleRef} title={draft.first ? "What should your Menu lean towards?" : "Your preferences"} lead={`Pick up to ${MAX_PREFERENCES}. Your Agent still mixes in other recipes each week.`}>
          <div className="pref-grid">
            {PREFERENCES.map((p) => {
              const on = plan.preferences.includes(p.id);
              return (
                <button key={p.id} type="button" className="pref" aria-pressed={on} disabled={!on && full} onClick={() => set({ preferences: toggle<Preference>(plan.preferences, p.id, MAX_PREFERENCES) })}>
                  <span className="pref__tick" aria-hidden>
                    {on ? <Icon name="check" size={18} /> : null}
                  </span>
                  <span className="pref__label">{p.label}</span>
                  <span className="pref__blurb">{p.blurb}</span>
                </button>
              );
            })}
          </div>
          {!valid ? <p className="muted">Pick at least one preference.</p> : null}
        </Question>
      );
      break;
    case "size":
      body = (
        <Question titleRef={titleRef} title="How many are you cooking for?" lead="Every recipe comes scaled to this many servings.">
          <div className="plan__size">
            <div>
              <h2>Number of people</h2>
              <Segmented<People> label="Number of people" options={PEOPLE} value={plan.people} onChange={(people) => set({ people })} />
            </div>
            <div>
              <h2>Recipes per week</h2>
              <Segmented<number> label="Recipes per week" options={RECIPES_PER_WEEK} value={plan.recipesPerWeek} onChange={(recipesPerWeek) => set({ recipesPerWeek })} />
            </div>
          </div>
          {priceText ? (
            <div className="plan__price" aria-label="Price estimate">
              <p>About {priceText}</p>
              {priceNote}
            </div>
          ) : null}
        </Question>
      );
      break;
    case "goals":
      body = (
        <Question titleRef={titleRef} title="What do you want from your dinners?" lead={`Pick up to ${MAX_GOALS}, or skip. Your Agent writes your Menu toward them.`}>
          <div className="pref-grid" role="group" aria-label="Goals">
            {GOALS.map((g) => {
              const on = plan.goals.includes(g.id);
              return (
                <button key={g.id} type="button" className="pref" aria-pressed={on} onClick={() => pickGoal(g.id)}>
                  <span className="pref__tick" aria-hidden>
                    {on ? <Icon name="check" size={18} /> : null}
                  </span>
                  <span className="pref__label">{g.label}</span>
                  <span className="pref__blurb">{g.blurb}</span>
                </button>
              );
            })}
          </div>
          <LimitNote message={limit === "goals" ? limitMessage("goals") : null} tap={limitTap} />
        </Question>
      );
      break;
    case "goals_reassurance":
      body = (
        <Question titleRef={titleRef} title="Your Menu will follow your goals" lead="Here's what your Agent does with them every week. You can change them from your plan anytime.">
          {noGoals ? (
            <p className="plan__lead">No goals picked: your Agent writes a balanced Menu from your preferences.</p>
          ) : (
            <ul className="plan__assure" aria-label="How your goals shape your Menu">
              {plan.goals.map((id) => {
                const g = GOALS.find((x) => x.id === id);
                return g ? (
                  <li key={id} className="plan__assure-item">
                    <span className="plan__assure-tick" aria-hidden>
                      <Icon name="check" size={18} />
                    </span>
                    <span>
                      <strong>{g.label}</strong> {g.shapes}
                    </span>
                  </li>
                ) : null;
              })}
            </ul>
          )}
        </Question>
      );
      break;
    case "nutrition_goals":
      body = (
        <Question titleRef={titleRef} title="Any nutrition goals?" lead={`Pick up to ${MAX_GOALS}, or skip. Recipes that meet one wear a badge on your Menu.`}>
          <div className="pref-grid" role="group" aria-label="Nutrition goals">
            {NUTRITION_GOALS.map((g) => {
              const on = plan.nutritionGoals.includes(g.id);
              return (
                <button key={g.id} type="button" className="pref" aria-pressed={on} onClick={() => pickNutritionGoal(g.id)}>
                  <span className="pref__tick" aria-hidden>
                    {on ? <Icon name="check" size={18} /> : null}
                  </span>
                  <span className="pref__label">{g.label}</span>
                  <span className="pref__blurb">{g.blurb}</span>
                </button>
              );
            })}
          </div>
          <LimitNote message={limit === "nutrition goals" ? limitMessage("nutrition goals") : null} tap={limitTap} />
        </Question>
      );
      break;
    case "diet":
      body = (
        <Question titleRef={titleRef} title="How do you eat?" lead="Pick one, or skip. It decides which proteins your Agent cooks with.">
          <div className="pref-grid" role="group" aria-label="Diet">
            {DIETS.map((d) => (
              <button key={d.id} type="button" className="pref" aria-pressed={plan.diet === d.id} onClick={() => pickDiet(d.id)}>
                <span className="pref__tick pref__tick--round" aria-hidden>
                  {plan.diet === d.id ? <Icon name="check" size={18} /> : null}
                </span>
                <span className="pref__label">{d.label}</span>
                <span className="pref__blurb">{d.blurb}</span>
              </button>
            ))}
          </div>
        </Question>
      );
      break;
    case "avoid":
      body = (
        <Question titleRef={titleRef} title="Anything to avoid?" lead="Your Agent leaves these out, but always check each recipe's ingredients before you cook.">
          <div className="chips" role="group" aria-label="Nothing to avoid">
            <button type="button" className="chip" aria-pressed={nothingToAvoid} onClick={pickNothing}>
              Nothing to avoid
            </button>
          </div>
          <h2>Allergens</h2>
          <div className="chips" role="group" aria-label="Allergens to avoid">
            {ALLERGENS.map((a) => (
              <button key={a.id} type="button" className="chip" aria-pressed={plan.avoidAllergens.includes(a.id)} onClick={() => toggleAllergen(a.id)}>
                {a.label}
              </button>
            ))}
          </div>
          <h2>Common dislikes</h2>
          <div className="chips" role="group" aria-label="Common dislikes">
            {QUICK_DISLIKES.map((w) => (
              <button key={w} type="button" className="chip" aria-pressed={typed.some((t) => same(t, w))} onClick={() => toggleDislike(w)}>
                {w}
              </button>
            ))}
          </div>
          <label className="plan__field">
            Ingredients you don't eat
            <input className="plan__input" value={avoidText} placeholder="cilantro, pork, mushrooms" onChange={(e) => typeDislikes(e.target.value)} />
          </label>
          <label className="plan__field">
            Anything else for your Agent
            <textarea className="plan__input" rows={2} value={plan.notes} placeholder="Kids are 4 and 7. We like it a little spicy." onChange={(e) => set({ notes: e.target.value })} />
          </label>
        </Question>
      );
      break;
    case "cuisines":
      body = (
        <Question titleRef={titleRef} title="Which cuisines?" lead={TAP_HINT}>
          <TasteList kind="cuisine" label="Cuisines" items={CUISINES} tastes={plan.tastes} onChange={setTastes} />
        </Question>
      );
      break;
    case "proteins":
      body = (
        <Question titleRef={titleRef} title="Which proteins?" lead={proteinsLead(plan.diet)}>
          <TasteList kind="protein" label="Proteins" items={PROTEINS.filter((p) => offered.has(p.id))} tastes={plan.tastes} onChange={setTastes} />
        </Question>
      );
      break;
    case "dish_types":
      body = (
        <Question titleRef={titleRef} title="What kinds of dishes?" lead={TAP_HINT}>
          <TasteList kind="dish_type" label="Dish types" items={DISH_TYPES} tastes={plan.tastes} onChange={setTastes} />
        </Question>
      );
      break;
    case "summary":
      body = (
        <Question titleRef={titleRef} title={draft.first ? "Here's your plan" : "Your plan"} lead="Your Agent writes each week's Menu from it. Change it whenever you like.">
          <div className="plan__summary" role="region" aria-label="Plan summary">
            <p className="plan__big">{sum.meals}</p>
            <dl className="plan__facts">
              <Fact term="Total servings" value={String(sum.servings)} edit="size" />
              {priceText ? <Fact term="Price" value={priceText} edit="size" /> : null}
              <Fact term="Preferences" value={sum.preferences} edit="preferences" />
              <Fact term="Goals" value={sum.goals} edit="goals" />
              <Fact term="Nutrition goals" value={sum.nutritionGoals} edit="nutrition_goals" />
              <Fact term="Diet" value={sum.diet} edit="diet" />
              <Fact term="Likes" value={sum.likes} edit="cuisines" />
              <Fact term="Dislikes" value={sum.dislikes} edit="cuisines" />
              <Fact term="Avoid" value={sum.avoid} edit="avoid" />
            </dl>
            {priceNote}
          </div>
        </Question>
      );
      break;
  }

  const last = step === SUMMARY_STEP;
  return (
    <div className={last ? "plan plan--last" : "plan"}>
      <div className="plan__progress">
        <div
          className="plan__bar"
          role="progressbar"
          aria-label="Plan progress"
          aria-valuemin={1}
          aria-valuemax={SUMMARY_STEP}
          aria-valuenow={step}
          aria-valuetext={`Step ${step} of ${SUMMARY_STEP}`}
        >
          {/* One segment per step, filled up to this one: classes only, no inline width (#101). */}
          {STEPS.map((s, i) => (
            <span key={s} className={i < step ? "plan__seg is-done" : "plan__seg"} />
          ))}
        </div>
        <p className="plan__count">
          Step {step} of {SUMMARY_STEP}
        </p>
      </div>

      <div className="plan__main">{body}</div>

      {last ? null : (
        <aside className="plan__summary plan__summary--side" aria-label="Plan so far">
          <h2>Your plan so far</h2>
          <p className="plan__big">{sum.meals}</p>
          <dl className="plan__facts">
            <Fact term="Total servings" value={String(sum.servings)} />
            {priceText ? <Fact term="Price" value={priceText} /> : null}
            <Fact term="Preferences" value={sum.preferences} />
            <Fact term="Goals" value={sum.goals} />
            <Fact term="Nutrition goals" value={sum.nutritionGoals} />
            <Fact term="Diet" value={sum.diet} />
            <Fact term="Likes" value={sum.likes} />
            <Fact term="Dislikes" value={sum.dislikes} />
            <Fact term="Avoid" value={sum.avoid} />
          </dl>
          {priceText ? <p className="muted plan__price-note">{REAL_TOTAL_NOTE}</p> : null}
        </aside>
      )}

      <footer className="plan__nav">
        {last ? (
          // Next to the button it is about, so a failed save shows in view (#101).
          <>
            {error ? <ErrorState message={error} /> : null}
            {!valid ? <p className="muted">Pick at least one preference.</p> : null}
          </>
        ) : (
          <p className="plan__line">
            {sum.meals} · {sum.servings} servings
          </p>
        )}
        <div className="plan__nav-btns">
          <button type="button" className="btn plan__back" disabled={step === 1 || saving} onClick={() => goTo(back)}>
            <Icon name="back" size={18} /> Back
          </button>
          {/* The last step's primary action sits where Next was, so it is in view at any window height (#101). */}
          {last ? (
            <button type="button" className="btn btn--primary plan__next" disabled={!valid || saving} onClick={save}>
              {saving ? <Spinner /> : null} {draft.first ? "Select this plan" : "Save plan"}
            </button>
          ) : (
            <button type="button" className="btn btn--primary plan__next" disabled={id === "preferences" && !valid} onClick={() => goTo(next)}>
              {answered[id] ? "Next" : "Skip"}
            </button>
          )}
        </div>
      </footer>
    </div>
  );
}

export function PlanPicker() {
  const { menu } = useAdapters();
  const saved = useAsync(() => menu.getPlan(), [menu]);
  // Decided once the saved Plan is in: a step in the URL means "carry on" (the draft holds the answers); none means a
  // fresh open, from the saved Plan on its summary, or from the defaults on step 1.
  const [initial, setInitial] = useState<Draft | null>(null);
  useEffect(() => {
    if (initial || saved.loading || saved.error) return;
    const step = stepFromParam(parseStep(location.hash));
    const draft = step ? readDraft() : null;
    if (!draft) clearDraft();
    setInitial(draft ?? draftFrom(saved.data));
    if (!step) goTo(saved.data ? SUMMARY_STEP : 1, { replace: true });
  }, [initial, saved.loading, saved.error, saved.data]);
  if (saved.error) return <ErrorState message={saved.error} onRetry={saved.reload} />;
  if (!initial) return <Spinner label="Loading your plan" />;
  return <PlanSteps initial={initial} />;
}
