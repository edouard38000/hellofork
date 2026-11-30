// The Plan picker (ticket #8), after a meal-kit service's plans page: preference cards (up to 6), the plan size
// (people 2/3/4/6 and recipes per week 2–6 as segmented toggles), anything to avoid, and a summary panel with the
// green button. Saving the Plan (menu.savePlan) goes to the Menu, where the Agent writes the week from it.
import { useEffect, useState } from "react";
import { ALLERGENS, PEOPLE, PREFERENCES, RECIPES_PER_WEEK, type Allergen, type People, type Plan, type Preference } from "../../contract";
import { useAdapters } from "../../adapters";
import { navigate } from "../../lib/router";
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
};

/** "cilantro, pork , no mushrooms" → ["cilantro", "pork", "no mushrooms"]. */
export function splitAvoid(text: string): string[] {
  return text
    .split(/[,\n]/)
    .map((s) => s.trim())
    .filter(Boolean);
}

function toggle<T>(list: T[], item: T, max = Infinity): T[] {
  if (list.includes(item)) return list.filter((x) => x !== item);
  return list.length >= max ? list : [...list, item];
}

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

function PlanForm({ initial, first }: { initial: Plan; first: boolean }) {
  const { menu } = useAdapters();
  const [plan, setPlan] = useState<Plan>(initial);
  const [avoidText, setAvoidText] = useState(initial.avoidIngredients.join(", "));
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const set = (patch: Partial<Plan>) => setPlan((p) => ({ ...p, ...patch }));
  const valid = plan.preferences.length > 0;
  const full = plan.preferences.length >= MAX_PREFERENCES;

  async function save() {
    if (!valid) return;
    setSaving(true);
    setError(null);
    try {
      await menu.savePlan({ ...plan, avoidIngredients: splitAvoid(avoidText), notes: plan.notes.trim() });
      navigate({ screen: "menu" });
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      setSaving(false);
    }
  }

  const servings = plan.people * plan.recipesPerWeek;
  const avoid = [...plan.avoidAllergens.map((a) => ALLERGENS.find((x) => x.id === a)?.label ?? a), ...splitAvoid(avoidText)];

  return (
    <div className="plan">
      <div className="plan__main">
        <header className="plan__head">
          <h1>{first ? "Personalize your plan" : "Your plan"}</h1>
          <p className="plan__lead">Your Agent writes each week's Menu from it. Change it whenever you like.</p>
        </header>

        <section aria-labelledby="plan-prefs">
          <h2 id="plan-prefs">1. Choose your preferences</h2>
          <p className="muted">
            Pick up to {MAX_PREFERENCES}. You'll still see a mix of recipes on your Menu.
          </p>
          <div className="pref-grid">
            {PREFERENCES.map((p) => {
              const on = plan.preferences.includes(p.id);
              return (
                <button
                  key={p.id}
                  type="button"
                  className="pref"
                  aria-pressed={on}
                  disabled={!on && full}
                  onClick={() => set({ preferences: toggle<Preference>(plan.preferences, p.id, MAX_PREFERENCES) })}
                >
                  <span className="pref__tick" aria-hidden>
                    {on ? <Icon name="check" size={18} /> : null}
                  </span>
                  <span className="pref__label">{p.label}</span>
                  <span className="pref__blurb">{p.blurb}</span>
                </button>
              );
            })}
          </div>
        </section>

        <section aria-labelledby="plan-size">
          <h2 id="plan-size">2. Customize your plan size</h2>
          <div className="plan__size">
            <div>
              <h3>Number of people</h3>
              <Segmented<People> label="Number of people" options={PEOPLE} value={plan.people} onChange={(people) => set({ people })} />
            </div>
            <div>
              <h3>Recipes per week</h3>
              <Segmented<number> label="Recipes per week" options={RECIPES_PER_WEEK} value={plan.recipesPerWeek} onChange={(recipesPerWeek) => set({ recipesPerWeek })} />
            </div>
          </div>
        </section>

        <section aria-labelledby="plan-avoid">
          <h2 id="plan-avoid">3. Anything to avoid?</h2>
          <p className="muted">Your Agent never uses these.</p>
          <div className="chips" role="group" aria-label="Allergens to avoid">
            {ALLERGENS.map((a) => (
              <button key={a.id} type="button" className="chip" aria-pressed={plan.avoidAllergens.includes(a.id)} onClick={() => set({ avoidAllergens: toggle<Allergen>(plan.avoidAllergens, a.id) })}>
                {a.label}
              </button>
            ))}
          </div>
          <label className="plan__field">
            Ingredients you don't eat
            <input className="plan__input" value={avoidText} placeholder="cilantro, pork, mushrooms" onChange={(e) => setAvoidText(e.target.value)} />
          </label>
          <label className="plan__field">
            Anything else for your Agent
            <textarea className="plan__input" rows={2} value={plan.notes} placeholder="Kids are 4 and 7. We like it a little spicy." onChange={(e) => set({ notes: e.target.value })} />
          </label>
        </section>
      </div>

      <aside className="plan__summary" aria-label="Plan summary">
        <h2>Your plan</h2>
        <p className="plan__big">
          {plan.recipesPerWeek} meals for {plan.people} people per week
        </p>
        <dl className="plan__facts">
          <div>
            <dt>Total servings</dt>
            <dd>{servings}</dd>
          </div>
          <div>
            <dt>Preferences</dt>
            <dd>{plan.preferences.map((id) => PREFERENCES.find((p) => p.id === id)?.label).join(", ") || "None yet"}</dd>
          </div>
          <div>
            <dt>Avoid</dt>
            <dd>{avoid.join(", ") || "Nothing"}</dd>
          </div>
          <div>
            <dt>On your Menu</dt>
            <dd>{Math.min(18, Math.max(6, plan.recipesPerWeek * 3))} recipes to pick from</dd>
          </div>
        </dl>
        {error ? <ErrorState message={error} /> : null}
        <button type="button" className="btn btn--primary btn--block plan__save" disabled={!valid || saving} onClick={save}>
          {saving ? <Spinner /> : null} {first ? "Select this plan" : "Save plan"}
        </button>
        {!valid ? <p className="muted">Pick at least one preference.</p> : null}
      </aside>
    </div>
  );
}

export function PlanPicker() {
  const { menu } = useAdapters();
  const saved = useAsync(() => menu.getPlan(), [menu]);
  // Keep the form mounted once loaded, so a reload never resets what the person picked.
  const [initial, setInitial] = useState<{ plan: Plan; first: boolean } | null>(null);
  useEffect(() => {
    if (!initial && !saved.loading && !saved.error) setInitial({ plan: saved.data ?? DEFAULT_PLAN, first: !saved.data });
  }, [initial, saved.loading, saved.error, saved.data]);
  if (saved.error) return <ErrorState message={saved.error} onRetry={saved.reload} />;
  if (!initial) return <Spinner label="Loading your plan" />;
  return <PlanForm initial={initial.plan} first={initial.first} />;
}
