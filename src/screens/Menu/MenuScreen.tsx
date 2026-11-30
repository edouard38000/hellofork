// The Menu (ticket #8), after a meal-kit service's weekly menu: "Menu for <week>", week tabs (this week and the next
// two), filters, a 3-column card grid and a sticky picks bar. When a week has no Menu the person's Agent writes one
// from the Plan (menu.writeMenu); the screen polls menu.getMenu while it is "writing", so cards show up as they are
// stored and their photos as they are found. Picks stop at the Plan's recipes per week (menu.setPicks); Swap asks
// the Agent for a replacement card (menu.swapCard, a job polled with jobs.get).
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { PREFERENCES, type Job, type Menu, type Preference, type RecipeCard, type WeekId, type WeekSummary } from "../../contract";
import { isPhone, useAdapters } from "../../adapters";
import { minutesLabel } from "../../lib/format";
import { href } from "../../lib/router";
import { Icon } from "../../ui/Icon";
import { ErrorState, Photo, Spinner, useAsync } from "../../ui/components";
import "./menu.css";

/** How often the screen polls a Menu being written or a swap job (ms). */
export const POLL_MS = 1000;
const FINAL: Job["status"][] = ["done", "no_recipe", "failed", "cancelled"];

export type Filters = { prefs: Preference[]; quick: boolean; light: boolean };
export const NO_FILTERS: Filters = { prefs: [], quick: false, light: false };
export const QUICK_MINUTES = 30;
export const LIGHT_CALORIES = 650;

/** The cards the filters let through: any picked preference, and each of "under 30 min" and "under 650 cal". */
export function applyFilters(cards: RecipeCard[], f: Filters): RecipeCard[] {
  return cards.filter(
    (c) =>
      (f.prefs.length === 0 || c.preferences.some((p) => f.prefs.includes(p))) &&
      (!f.quick || c.totalMinutes <= QUICK_MINUTES) &&
      (!f.light || c.calories <= LIGHT_CALORIES),
  );
}

function prefLabel(p: Preference): string {
  return PREFERENCES.find((x) => x.id === p)?.label ?? p;
}

function WeekTabs({ weeks, current }: { weeks: WeekSummary[]; current: WeekId }) {
  return (
    <nav className="week-tabs" aria-label="Weeks">
      {weeks.map((w) => (
        <a key={w.id} className="week-tabs__tab" href={href({ screen: "menu", week: w.id })} aria-current={w.id === current ? "page" : undefined}>
          <span className="week-tabs__when">{w.kind === "current" ? "This week" : w.id === weeks[1]?.id ? "Next week" : "In 2 weeks"}</span>
          <span className="week-tabs__dates">{w.label}</span>
        </a>
      ))}
    </nav>
  );
}

function Card({
  card,
  week,
  picked,
  canPick,
  swapping,
  busy,
  onPick,
  onSwap,
}: {
  card: RecipeCard;
  week: WeekId;
  picked: boolean;
  canPick: boolean;
  swapping: boolean;
  busy: boolean;
  onPick: () => void;
  onSwap: () => void;
}) {
  const { photos } = useAdapters();
  const meta = [minutesLabel(card.totalMinutes), card.tags.slice(0, 2).join(" • ")].filter(Boolean).join(" | ");
  return (
    <article className={`mcard${picked ? " mcard--picked" : ""}${swapping ? " mcard--swapping" : ""}`} aria-label={card.title}>
      <a className="mcard__link" href={href({ screen: "recipe", id: card.id, week })}>
        <div className="mcard__media">
          <Photo photo={card.photo} src={card.photo ? photos.src(card.photo) : null} alt={card.title} className="mcard__photo" />
          {card.label ? <span className="mcard__pill">{card.label}</span> : null}
          {swapping ? (
            <div className="mcard__veil">
              <Spinner /> Writing another recipe…
            </div>
          ) : null}
        </div>
        <div className="mcard__body">
          <h3 className="mcard__title">{card.title}</h3>
          <p className="mcard__sub">{card.subtitle}</p>
        </div>
      </a>
      <div className="mcard__foot">
        <span className="mcard__meta">
          {meta}
          <span className="mcard__cal"> · {card.calories} cal</span>
        </span>
        <div className="mcard__actions">
          <button type="button" className="btn btn--ghost mcard__swap" onClick={onSwap} disabled={swapping || busy} aria-label={`Swap ${card.title}`}>
            <Icon name="refresh" size={18} /> Swap
          </button>
          <button
            type="button"
            className={`btn ${picked ? "btn--primary" : "btn--secondary"} mcard__pick`}
            aria-pressed={picked}
            aria-label={picked ? `Remove ${card.title}` : `Add ${card.title}`}
            disabled={swapping || busy || (!picked && !canPick)}
            onClick={onPick}
          >
            {picked ? <Icon name="check" size={18} /> : <Icon name="plus" size={18} />}
            {picked ? "Added" : "Add"}
          </button>
        </div>
      </div>
    </article>
  );
}

function Placeholder() {
  return (
    <div className="mcard mcard--ghost" aria-hidden>
      <div className="mcard__media mcard__shimmer" />
      <div className="mcard__body">
        <span className="mcard__line mcard__shimmer" />
        <span className="mcard__line mcard__line--short mcard__shimmer" />
      </div>
    </div>
  );
}

function MenuView({ week, hasPlan }: { week: WeekSummary; hasPlan: boolean }) {
  const { menu: menus, jobs } = useAdapters();
  const [menu, setMenu] = useState<Menu | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [job, setJob] = useState<Job | null>(null);
  const [swaps, setSwaps] = useState<Record<string, string>>({});
  const [filters, setFilters] = useState<Filters>(NO_FILTERS);
  const [busy, setBusy] = useState(false);
  const seq = useRef(0);
  const pickSeq = useRef(0);
  const loading = useRef(false);
  // The last Menu job seen: a failed Menu drops its jobId, but the job still holds the reason.
  const lastJob = useRef<string | null>(null);

  const load = useCallback(async () => {
    const mine = seq.current;
    loading.current = true;
    try {
      const m = await menus.getMenu(week.id);
      if (mine !== seq.current) return;
      setMenu(m);
      setError(null);
      if (m.jobId) lastJob.current = m.jobId;
      const jobId = m.jobId ?? (m.status === "failed" ? lastJob.current : null);
      if (jobId) jobs.get(jobId).then((j) => mine === seq.current && setJob(j), () => undefined);
    } catch (e) {
      if (mine === seq.current) setError(e instanceof Error ? e.message : String(e));
    } finally {
      loading.current = false;
    }
  }, [menus, jobs, week.id]);

  useEffect(() => {
    seq.current += 1;
    setMenu(null);
    setJob(null);
    setSwaps({});
    setFilters(NO_FILTERS);
    void load();
  }, [load]);

  // Poll while the Agent writes: cards and photos arrive in the store one by one.
  const writing = menu?.status === "writing";
  useEffect(() => {
    if (!writing) return;
    // Skip a tick while the last request is still out, so replies can't arrive out of order.
    const t = setInterval(() => void (loading.current || load()), POLL_MS);
    return () => clearInterval(t);
  }, [writing, load]);

  // Poll each swap job; when it ends, reload the Menu (the new card sits in the old one's place).
  const swapIds = Object.values(swaps).join(",");
  const checking = useRef(false);
  useEffect(() => {
    if (!swapIds) return;
    const t = setInterval(async () => {
      if (checking.current) return;
      checking.current = true;
      try {
        await checkSwaps();
      } finally {
        checking.current = false;
      }
    }, POLL_MS);
    async function checkSwaps() {
      for (const [recipeId, jobId] of Object.entries(swaps)) {
        const j = await jobs.get(jobId).catch(() => null);
        if (!j || !FINAL.includes(j.status)) continue;
        setSwaps((s) => {
          const next = { ...s };
          delete next[recipeId];
          return next;
        });
        if (j.status === "failed") setError(j.error ?? "Your Agent couldn't write another recipe.");
        await load();
      }
    }
    return () => clearInterval(t);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [swapIds, jobs, load]);

  async function write() {
    setBusy(true);
    setError(null);
    try {
      const j = await menus.writeMenu(week.id);
      setJob(j);
      await load();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }

  async function pick(card: RecipeCard) {
    if (!menu) return;
    const picks = menu.picks.includes(card.id) ? menu.picks.filter((id) => id !== card.id) : [...menu.picks, card.id];
    if (picks.length > menu.pickLimit) return;
    setMenu({ ...menu, picks });
    // Only the newest reply counts, so quick clicks can't be undone by a slow earlier answer.
    const mine = ++pickSeq.current;
    try {
      const next = await menus.setPicks(week.id, picks);
      if (mine === pickSeq.current) setMenu(next);
    } catch (e) {
      if (mine !== pickSeq.current) return;
      setError(e instanceof Error ? e.message : String(e));
      void load();
    }
  }

  async function swap(card: RecipeCard) {
    setError(null);
    try {
      const j = await menus.swapCard(week.id, card.id);
      if (FINAL.includes(j.status)) await load();
      else setSwaps((s) => ({ ...s, [card.id]: j.id }));
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  }

  const cards = menu?.cards ?? [];
  const shown = useMemo(() => applyFilters(cards, filters), [cards, filters]);
  const prefsOnMenu = useMemo(() => PREFERENCES.map((p) => p.id).filter((id) => cards.some((c) => c.preferences.includes(id))), [cards]);
  const past = week.kind === "past";

  if (!menu) return error ? <ErrorState message={error} onRetry={load} /> : <Spinner label="Loading the Menu" />;

  const picks = menu.picks.length;
  const full = picks >= menu.pickLimit;
  const expected = job?.progress?.total ?? menu.pickLimit * 3;
  const ghosts = writing ? Math.max(0, expected - cards.length) : 0;
  const toggle = (patch: Partial<Filters>) => setFilters((f) => ({ ...f, ...patch }));

  return (
    <>
      {error ? <ErrorState message={error} onRetry={() => setError(null)} /> : null}

      {menu.status === "empty" || (menu.status === "failed" && cards.length === 0) ? (
        <section className="menu-empty" aria-labelledby="menu-empty-title">
          <Icon name="fork" size={40} />
          <h2 id="menu-empty-title">{menu.status === "failed" ? "Your Agent couldn't write this Menu" : "No Menu for this week yet"}</h2>
          <p className="muted">
            {menu.status === "failed" && job?.error
              ? job.error
              : hasPlan
                ? `Your Agent writes about ${Math.min(18, Math.max(6, menu.pickLimit * 3))} recipes that fit your plan. You pick ${menu.pickLimit}.`
                : "Pick your plan first: your Agent writes the Menu from it."}
          </p>
          {hasPlan ? (
            <button type="button" className="btn btn--primary menu-empty__go" onClick={write} disabled={busy || past}>
              {busy ? <Spinner /> : <Icon name="fork" size={20} />} {menu.status === "failed" ? "Try again" : "Write my Menu"}
            </button>
          ) : isPhone() ? (
            <p className="muted">Choose your plan in HelloFork on your computer.</p>
          ) : (
            <a className="btn btn--primary menu-empty__go" href={href({ screen: "plan" })}>
              Choose your plan
            </a>
          )}
        </section>
      ) : (
        <>
          {writing ? (
            <div className="menu-writing" role="status">
              <Spinner />
              <span>
                <strong>{job?.stepLabel ?? "Your Agent is writing your Menu"}</strong>
                {job?.progress ? ` · ${job.progress.done} of ${job.progress.total}` : null}
              </span>
            </div>
          ) : null}

          <div className="menu-filters" role="group" aria-label="Filters">
            {prefsOnMenu.map((p) => (
              <button key={p} type="button" className="chip" aria-pressed={filters.prefs.includes(p)} onClick={() => toggle({ prefs: filters.prefs.includes(p) ? filters.prefs.filter((x) => x !== p) : [...filters.prefs, p] })}>
                {prefLabel(p)}
              </button>
            ))}
            <button type="button" className="chip" aria-pressed={filters.quick} onClick={() => toggle({ quick: !filters.quick })}>
              <Icon name="clock" size={16} /> {QUICK_MINUTES} min or less
            </button>
            <button type="button" className="chip" aria-pressed={filters.light} onClick={() => toggle({ light: !filters.light })}>
              Under {LIGHT_CALORIES} cal
            </button>
            {menu.status !== "writing" && !past ? (
              <button type="button" className="btn btn--ghost menu-filters__rewrite" onClick={write} disabled={busy || swapIds !== ""}>
                <Icon name="refresh" size={18} /> Write a new Menu
              </button>
            ) : null}
          </div>

          <div className="menu-grid">
            {shown.map((c) => (
              <Card
                key={c.id}
                card={c}
                week={week.id}
                picked={menu.picks.includes(c.id)}
                canPick={!full && !past}
                swapping={c.id in swaps}
                busy={writing || past}
                onPick={() => void pick(c)}
                onSwap={() => void swap(c)}
              />
            ))}
            {Array.from({ length: ghosts }, (_, i) => (
              <Placeholder key={`ghost-${i}`} />
            ))}
          </div>
          {shown.length === 0 && cards.length > 0 ? <p className="muted menu-none">No recipes match these filters.</p> : null}
        </>
      )}

      <div className="picks-bar">
        <div className="picks-bar__inner">
          <div className="picks-bar__count" aria-live="polite">
            <strong className="num">
              {picks} of {menu.pickLimit}
            </strong>{" "}
            recipes picked
            <span className="picks-bar__dots" aria-hidden>
              {Array.from({ length: menu.pickLimit }, (_, i) => (
                <span key={i} className={i < picks ? "is-on" : undefined} />
              ))}
            </span>
          </div>
          <a className={`btn btn--primary picks-bar__go${picks === 0 ? " is-disabled" : ""}`} href={href({ screen: "box", week: week.id })} aria-disabled={picks === 0}>
            {full ? "See your box" : `Pick ${menu.pickLimit - picks} more`}
          </a>
        </div>
      </div>
    </>
  );
}

export function MenuScreen({ week }: { week?: WeekId }) {
  const { menu } = useAdapters();
  const weeks = useAsync(() => menu.listWeeks(), [menu]);
  const plan = useAsync(() => menu.getPlan(), [menu]);
  if (weeks.error) return <ErrorState message={weeks.error} onRetry={weeks.reload} />;
  if (!weeks.data || plan.loading) return <Spinner label="Loading the Menu" />;
  const tabs = weeks.data.filter((w) => w.kind !== "past");
  const current = tabs.find((w) => w.id === week) ?? weeks.data.find((w) => w.id === week) ?? tabs.find((w) => w.kind === "current") ?? tabs[0];
  if (!current) return <ErrorState message="No weeks to show." />;
  return (
    <div className="menu">
      <header className="menu__head">
        <div>
          <h1>Menu for {current.label}</h1>
          {plan.data ? (
            <p className="menu__plan">
              {plan.data.recipesPerWeek} meals for {plan.data.people} people · {plan.data.preferences.map(prefLabel).join(", ")}{" "}
              {isPhone() ? null : <a href={href({ screen: "plan" })}>Edit plan</a>}
            </p>
          ) : null}
        </div>
        <WeekTabs weeks={tabs} current={current.id} />
      </header>
      <MenuView key={current.id} week={current} hasPlan={!!plan.data} />
    </div>
  );
}
