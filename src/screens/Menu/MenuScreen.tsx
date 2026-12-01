// The Menu (ticket #8), after a meal-kit service's weekly menu: "Menu for <week>", week tabs (this week and the next
// two), filters, a 3-column card grid and a sticky picks bar. When a week has no Menu the person's Agent writes one
// from the Plan (menu.writeMenu); the screen polls menu.getMenu while it is "writing", so cards show up as they are
// stored, each with the picture the core draws for it (ticket #104). Picks stop at the Plan's recipes per week (menu.setPicks); Swap asks
// the Agent for a replacement card (menu.swapCard, a job polled with jobs.get).
// Ticket #55: a failed Menu shows the core's reason (Menu.error); a coming week with fewer cards than picks offers
// to write the rest; cards carry HelloFork's labels with an explanation; the first card is featured on wide
// screens; "Pick for me" fills the remaining picks in the core's suggested order (Menu.suggestedPicks).
// Ticket #61: a click on a card's body opens its quick view over the Menu (QuickView.tsx); the card's link still
// points at the full Recipe page for a new tab.
import { useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import { CARD_LABELS, NUTRITION_GOALS, PREFERENCES, type CardLabel, type GoalBadge, type Job, type Menu, type Preference, type RecipeCard, type WeekId, type WeekSummary } from "../../contract";
import { isPhone, useAdapters } from "../../adapters";
import { minutesLabel } from "../../lib/format";
import { PRICE_SOURCE, REAL_TOTAL_NOTE, servingLabel } from "../../lib/price";
import { href, navigate } from "../../lib/router";
import { Icon } from "../../ui/Icon";
import { ErrorState, Spinner, useAsync } from "../../ui/components";
import { DishPicture, FoodIcon } from "../../ui/pictures";
import { QuickView, useView, viewHref } from "./QuickView";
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

/** The picks "Pick for me" sets: the current ones, then the suggested order's unpicked cards, up to the limit. */
export function pickForMe(menu: Menu): string[] {
  const rest = menu.suggestedPicks.filter((id) => !menu.picks.includes(id) && menu.cards.some((c) => c.id === id));
  return [...menu.picks, ...rest].slice(0, Math.max(menu.picks.length, menu.pickLimit));
}

/** The card's badges: the Plan's nutrition goals its Recipe meets, with the figure (#106). Nothing when none. */
export function GoalBadges({ badges }: { badges: readonly GoalBadge[] }) {
  if (badges.length === 0) return null;
  return (
    <ul className="goal-badges" aria-label="Nutrition goals it meets">
      {badges.map((b) => (
        <li key={b.goal} className="goal-badge">
          <FoodIcon name={NUTRITION_GOALS.find((g) => g.id === b.goal)?.icon} size={18} className="goal-badge__icon" />
          {b.text}
        </li>
      ))}
    </ul>
  );
}

/** A card's label pill with an info button; the explanation opens on click and closes with Escape. */
function LabelPill({ label }: { label: CardLabel }) {
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const id = useId();
  const { label: words, why } = CARD_LABELS[label];
  return (
    <div
      className="mcard__label"
      onKeyDown={(e) => {
        if (e.key !== "Escape" || !open) return;
        e.stopPropagation();
        setOpen(false);
        button.current?.focus();
      }}
    >
      <span className="mcard__pill">{words}</span>
      <button ref={button} type="button" className="mcard__info" aria-label={`What "${words}" means`} aria-expanded={open} aria-controls={open ? id : undefined} onClick={() => setOpen((o) => !o)}>
        <Icon name="info" size={18} />
      </button>
      {open ? (
        <p id={id} role="note" className="mcard__why">
          {why}
        </p>
      ) : null}
    </div>
  );
}

function Card({
  card,
  week,
  featured,
  picked,
  canPick,
  swapping,
  busy,
  onPick,
  onSwap,
  onOpen,
}: {
  card: RecipeCard;
  week: WeekId;
  featured: boolean;
  picked: boolean;
  canPick: boolean;
  swapping: boolean;
  busy: boolean;
  onPick: () => void;
  onSwap: () => void;
  onOpen: () => void;
}) {
  const meta = [minutesLabel(card.totalMinutes), card.tags.slice(0, 2).join(" • ")].filter(Boolean).join(" | ");
  return (
    <article className={`mcard${featured ? " mcard--featured" : ""}${picked ? " mcard--picked" : ""}${swapping ? " mcard--swapping" : ""}`} aria-label={card.title}>
      {/* The headline is clamped to two lines on screen; the link's name keeps all of it. */}
      {/* A plain click (or Enter) opens the quick view; a modified click still opens the full page in a new tab. */}
      <a
        className="mcard__link"
        href={href({ screen: "recipe", id: card.id, week })}
        aria-label={card.subtitle ? `${card.title}, ${card.subtitle}` : card.title}
        aria-haspopup="dialog"
        data-quick-view={card.id}
        onClick={(e) => {
          if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
          e.preventDefault();
          onOpen();
        }}
      >
        <div className="mcard__media">
          <DishPicture picture={card.picture} alt={card.title} className="mcard__picture" />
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
      {/* Outside the link: a button can't sit inside one. */}
      {card.label ? <LabelPill label={card.label} /> : null}
      <div className="mcard__foot">
        <GoalBadges badges={card.badges} />
        <span className="mcard__meta">
          {meta}
          <span className="mcard__cal"> · {card.calories} cal</span>
        </span>
        {/* Ticket #107: the core's Price estimate, never a real price. */}
        {card.priceEstimate ? (
          <span className="mcard__price" title={`${PRICE_SOURCE} ${REAL_TOTAL_NOTE}`}>
            {servingLabel(card.priceEstimate)}
          </span>
        ) : null}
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

function MenuView({ week, hasPlan, demo }: { week: WeekSummary; hasPlan: boolean; demo: boolean }) {
  const { menu: menus, jobs } = useAdapters();
  const [menu, setMenu] = useState<Menu | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [job, setJob] = useState<Job | null>(null);
  const [swaps, setSwaps] = useState<Record<string, string>>({});
  const [filters, setFilters] = useState<Filters>(NO_FILTERS);
  const [busy, setBusy] = useState(false);
  const seq = useRef(0);
  const pickSeq = useRef(0);
  const view = useView();
  // Set when this screen opened the quick view, so closing goes Back instead of adding a history entry.
  const pushed = useRef(false);
  const grid = useRef<HTMLDivElement>(null);
  const lastView = useRef<string | null>(null);
  // The open card's place in the grid, for when it is gone by the time the quick view closes (swapped, filtered).
  const lastIndex = useRef(0);
  const loading = useRef(false);

  const load = useCallback(async () => {
    const mine = seq.current;
    loading.current = true;
    try {
      const m = await menus.getMenu(week.id);
      if (mine !== seq.current) return;
      setMenu(m);
      setError(null);
      // The running job's step and progress; a failed Menu's reason comes with the Menu (`error`).
      if (m.jobId) jobs.get(m.jobId).then((j) => mine === seq.current && setJob(j), () => undefined);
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

  // Poll while the Agent writes: cards arrive in the store one by one.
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

  // When the quick view closes (×, backdrop, Escape or Back), focus goes back to its card, or to the card now in its
  // place when it was swapped or filtered away.
  useEffect(() => {
    const was = lastView.current;
    lastView.current = view;
    const links = [...(grid.current?.querySelectorAll<HTMLElement>("[data-quick-view]") ?? [])];
    if (view) {
      const i = links.findIndex((a) => a.dataset.quickView === view);
      if (i >= 0) lastIndex.current = i;
      return;
    }
    if (!was) return;
    const link = links.find((a) => a.dataset.quickView === was) ?? links[Math.min(lastIndex.current, links.length - 1)];
    link?.focus();
  }, [view]);

  function openView(card: RecipeCard) {
    pushed.current = true;
    location.hash = viewHref(week.id, card.id);
  }

  function closeView() {
    if (pushed.current) {
      pushed.current = false;
      history.back();
    } else navigate({ screen: "menu", week: week.id }, { replace: true });
  }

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
    await savePicks(menu.picks.includes(card.id) ? menu.picks.filter((id) => id !== card.id) : [...menu.picks, card.id]);
  }

  async function savePicks(picks: string[]) {
    if (!menu || picks.length > menu.pickLimit) return;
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
  const open = view ? (cards.find((c) => c.id === view) ?? null) : null;

  return (
    <>
      {error ? <ErrorState message={error} onRetry={() => setError(null)} /> : null}

      {menu.status === "empty" || (menu.status === "failed" && cards.length === 0) ? (
        <section className="menu-empty" aria-labelledby="menu-empty-title">
          <Icon name="fork" size={40} />
          <h2 id="menu-empty-title">{menu.status === "failed" ? "Your Agent couldn't write this Menu" : "No Menu for this week yet"}</h2>
          <p className="muted">
            {menu.status === "failed"
              ? (menu.error ?? job?.error ?? "")
              : hasPlan
                ? `${demo ? "Demo mode writes about" : "Your Agent writes about"} ${Math.min(18, Math.max(6, menu.pickLimit * 3))} ${demo ? "demo recipes" : "recipes"} that fit your plan. You pick ${menu.pickLimit}.`
                : demo
                  ? "Pick your plan first: Demo mode writes the Menu from it with demo recipes."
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
          {menu.status === "failed" ? (
            <div className="menu-note menu-note--failed" role="alert">
              <Icon name="alert" size={22} />
              <span>
                <strong>Your Agent couldn't finish this Menu.</strong> {menu.error ?? job?.error ?? ""}
              </span>
              {hasPlan && !past ? (
                <button type="button" className="btn btn--secondary menu-note__go" onClick={write} disabled={busy || swapIds !== ""}>
                  <Icon name="refresh" size={18} /> Try again
                </button>
              ) : null}
            </div>
          ) : null}

          {/* Demo mode's word on a short Menu (ticket #94); writing it again would give the same cards. */}
          {menu.note && !past ? (
            <div className="menu-note" role="status">
              <Icon name="info" size={22} />
              <span>{menu.note}</span>
            </div>
          ) : null}

          {menu.status === "ready" && !past && hasPlan && !menu.note && cards.length < menu.pickLimit ? (
            <div className="menu-note">
              <Icon name="fork" size={22} />
              <span>
                <strong>
                  Only {cards.length} {cards.length === 1 ? "recipe" : "recipes"} on this Menu so far.
                </strong>{" "}
                Your Agent can write the rest from your plan and keep {cards.length === 1 ? "this one" : "these"}.
              </span>
              <button type="button" className="btn btn--primary menu-note__go" onClick={write} disabled={busy || swapIds !== ""}>
                {busy ? <Spinner /> : <Icon name="fork" size={18} />} Write the rest of this Menu
              </button>
            </div>
          ) : null}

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

          <div className="menu-grid" ref={grid}>
            {shown.map((c, i) => (
              <Card
                key={c.id}
                card={c}
                week={week.id}
                featured={i === 0}
                picked={menu.picks.includes(c.id)}
                canPick={!full && !past}
                swapping={c.id in swaps}
                busy={writing || past}
                onPick={() => void pick(c)}
                onSwap={() => void swap(c)}
                onOpen={() => openView(c)}
              />
            ))}
            {Array.from({ length: ghosts }, (_, i) => (
              <Placeholder key={`ghost-${i}`} />
            ))}
          </div>
          {shown.length === 0 && cards.length > 0 ? <p className="muted menu-none">No recipes match these filters.</p> : null}
          {shown.some((c) => c.priceEstimate) ? (
            <p className="muted menu-prices">
              Prices are estimates. {PRICE_SOURCE} {REAL_TOTAL_NOTE}
            </p>
          ) : null}
          {open ? (
            <QuickView
              key={open.id}
              card={open}
              week={week.id}
              picked={menu.picks.includes(open.id)}
              canPick={!full && !past}
              busy={writing || past || open.id in swaps}
              onPick={() => void pick(open)}
              onSwap={() => {
                closeView();
                void swap(open);
              }}
              onClose={closeView}
            />
          ) : null}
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
          {!past && !writing && pickForMe(menu).length > picks ? (
            <button type="button" className="btn btn--secondary picks-bar__auto" onClick={() => void savePicks(pickForMe(menu))} disabled={swapIds !== ""}>
              Pick for me
            </button>
          ) : null}
          <a className={`btn btn--primary picks-bar__go${picks === 0 ? " is-disabled" : ""}`} href={href({ screen: "box", week: week.id })} aria-disabled={picks === 0}>
            {full ? "See your box" : `Pick ${menu.pickLimit - picks} more`}
          </a>
        </div>
      </div>
    </>
  );
}

export function MenuScreen({ week }: { week?: WeekId }) {
  const { menu, settings } = useAdapters();
  const weeks = useAsync(() => menu.listWeeks(), [menu]);
  const plan = useAsync(() => menu.getPlan(), [menu]);
  // The empty Menu's words depend on the mode (ticket #114): waited for, so Demo never flashes the Agent's words; a
  // Settings read that fails reads as not Demo.
  const prefs = useAsync(() => settings.get(), [settings]);
  if (weeks.error) return <ErrorState message={weeks.error} onRetry={weeks.reload} />;
  if (!weeks.data || plan.loading || prefs.loading) return <Spinner label="Loading the Menu" />;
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
      <MenuView key={current.id} week={current} hasPlan={!!plan.data} demo={prefs.data?.agent === "demo"} />
    </div>
  );
}
