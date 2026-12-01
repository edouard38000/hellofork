// The Order (ticket #10), laid out like a meal-kit service's checkout. An Agent with full cart fill gets "Fill my cart":
// order.start runs the Agent's Order run (a Job, polled with jobs.get); a cart that already has items asks first (keep
// them, empty it, or stop) and nothing is added until the person answers. When it is done, the OrderResult lists what
// was added, what was already there and what wasn't found, and the big button opens Instacart's checkout in the browser
// (settings.openExternal). The Order ends on Instacart (ticket #101): when an Order finishes, its checkout link opens
// by itself, once per Order (never again on a later visit), and the button stays. The core always gives a link: the
// Agent's checkout link when it is a safe instacart.com one, else the Store's Instacart page. HelloFork never checks
// out or pays. A list-only Agent, and Demo mode (which never opens Instacart), gets the Store list: one Instacart
// search link per Order line, no Agent run. While a picked Recipe isn't in the Box yet (still being written, or
// failed), the Order holds however the screen is reached: the same waiting text as the Box, the fill button disabled
// and no Store list (ticket #52; the core refuses order.start too).
// HelloFork can't see Instacart's checkout, so the person says when a week is Ordered (ticket #112): once an Order's
// checkout link has opened (by itself or from the button), the next visit to that week's Order asks "Did you place this
// order?". Yes marks the week Ordered (menu.markOrdered) and it shows in Past weeks; Not yet changes nothing and the
// question comes back next visit. "Mark as ordered" is on the Order in every mode (cart fill, Store list, Demo).
// The OrderResult has one entry per Box line, so a Fill List line that stands for several Box lines (one search) comes
// in several times; the screen shows each Fill List line once and counts them the way the job label does (ticket #75).
import { useEffect, useRef, useState } from "react";
import type { CartAnswer, Job, MissedLine, OrderResult, StoreList, WeekId, WeekSummary } from "../../contract";
import { useAdapters } from "../../adapters";
import { href } from "../../lib/router";
import { Icon } from "../../ui/Icon";
import { Sheet } from "../../ui/Sheet";
import { ErrorState, Spinner, useAsync } from "../../ui/components";
import { PickHoldNotice, usePickHold } from "../Box/pickHold";
import "./order.css";

const POLL_MS = 1000;
const POLL_MAX_MS = 8000;
/** The running Order's job id, so leaving the screen and coming back picks it up again. */
const JOB_KEY = "hellofork.order.job";
/** The Order jobs whose checkout link already opened by itself, so it opens once per Order. */
const OPENED_KEY = "hellofork.order.opened";
/** The weeks whose checkout link opened and that wait for "Did you place this order?". Kept across restarts: the
 *  person may pay on Instacart and come back after closing HelloFork. */
const ASKING_KEY = "hellofork.order.asking";

function askingWeeks(): string[] {
  try {
    const v = JSON.parse(localStorage.getItem(ASKING_KEY) ?? "[]") as unknown;
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : [];
  } catch {
    return [];
  }
}
/** Whether `week`'s Order asks "Did you place this order?" on the next visit. */
function setAsking(week: WeekId, on: boolean) {
  try {
    const rest = askingWeeks().filter((w) => w !== week);
    localStorage.setItem(ASKING_KEY, JSON.stringify(on ? [...rest, week].slice(-20) : rest));
  } catch {
    // Storage off: no question next visit; "Mark as ordered" is still there.
  }
}

function savedJob(week: WeekId): string | null {
  try {
    const v = JSON.parse(sessionStorage.getItem(JOB_KEY) ?? "null") as { week: string; id: string } | null;
    return v && v.week === week ? v.id : null;
  } catch {
    return null;
  }
}
function saveJob(week: WeekId, id: string | null) {
  try {
    if (id) sessionStorage.setItem(JOB_KEY, JSON.stringify({ week, id }));
    else sessionStorage.removeItem(JOB_KEY);
  } catch {
    // Storage off: the Order still runs, it just isn't picked up again after leaving the screen.
  }
}

/** True the first time it is asked for `jobId`: the Order's checkout link opens by itself only then. */
function firstOpen(jobId: string): boolean {
  try {
    const opened = JSON.parse(sessionStorage.getItem(OPENED_KEY) ?? "[]") as unknown;
    const ids = Array.isArray(opened) ? opened.filter((x): x is string => typeof x === "string") : [];
    if (ids.includes(jobId)) return false;
    sessionStorage.setItem(OPENED_KEY, JSON.stringify([...ids, jobId].slice(-20)));
    return true;
  } catch {
    // Storage off: a finished Order is taken once anyway (its saved job is dropped), so this is still one open.
    return true;
  }
}

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));
const FINAL = new Set<Job["status"]>(["done", "failed", "cancelled"]);

/** One entry per Fill List line: the first entry for each search phrase, in order. */
function oneRowPerLine<T extends { searchPhrase: string }>(lines: T[]): T[] {
  const seen = new Set<string>();
  return lines.filter((l) => {
    if (seen.has(l.searchPhrase)) return false;
    seen.add(l.searchPhrase);
    return true;
  });
}

function Note() {
  return (
    <p className="order__note">
      <Icon name="shield" size={18} /> HelloFork fills your cart only. You review and pay on Instacart yourself.
    </p>
  );
}

function SearchLink({ label, url }: { label: string; url: string }) {
  const { settings } = useAdapters();
  return (
    <button type="button" className="btn btn--secondary order__search" onClick={() => void settings.openExternal(url)} aria-label={`Search ${label} on Instacart`}>
      <Icon name="search" size={18} /> Search
    </button>
  );
}

function Missed({ title, entries, hint }: { title: string; entries: MissedLine[]; hint: string }) {
  const lines = oneRowPerLine(entries);
  if (!lines.length) return null;
  return (
    <section className="order__section" aria-label={title}>
      <h2 className="order__heading">
        {title} <span className="order__count num">{lines.length}</span>
      </h2>
      <p className="muted">{hint}</p>
      <ul className="order__list card">
        {lines.map((l) => (
          <li key={l.searchPhrase} className="order-row">
            <span className="order-row__name">{l.searchPhrase}</span>
            <SearchLink label={l.searchPhrase} url={l.searchUrl} />
          </li>
        ))}
      </ul>
    </section>
  );
}

/** What an Order did, with the checkout button. */
export function ResultView({ result }: { result: OrderResult }) {
  const { settings } = useAdapters();
  const added = oneRowPerLine(result.added);
  return (
    <>
      <div className="order__summary card">
        <p className="order__store">
          <Icon name="store" size={22} /> {result.store.name}
        </p>
        <p className="order__total">
          <span className="num">{added.length}</span> {added.length === 1 ? "item" : "items"} added to your cart
          {result.cartEmptied ? <span className="muted"> · cart emptied first</span> : null}
        </p>
        {!result.complete ? (
          <p className="notice notice--warn">
            <Icon name="alert" size={18} />
            <span className="notice__body">The Agent stopped partway. Add the rest with the search links below.</span>
          </p>
        ) : null}
        {result.checkoutUrl ? (
          <button
            type="button"
            className="btn btn--primary btn--block order__checkout"
            onClick={() => {
              setAsking(result.week, true);
              void settings.openExternal(result.checkoutUrl as string);
            }}
          >
            Review and pay on Instacart <Icon name="external" size={20} />
          </button>
        ) : (
          <p className="muted">Open your {result.store.name} cart on Instacart to review and pay.</p>
        )}
        <Note />
      </div>

      <Missed title="Not found" entries={result.notFound} hint="Instacart had no match for these. Search and add them by hand." />
      <Missed title="Already in your cart" entries={result.alreadyInCart} hint="Left as they were." />

      <section className="order__section" aria-label="Added">
        <h2 className="order__heading">
          Added <span className="order__count num">{added.length}</span>
        </h2>
        <ul className="order__list card">
          {added.map((a) => (
            <li key={a.searchPhrase} className="order-row">
              <span className="order-row__tick" aria-hidden>
                <Icon name="check" size={18} />
              </span>
              <span className="order-row__body">
                <span className="order-row__name">{a.product?.name ?? a.searchPhrase}</span>
                {a.product?.size ? <span className="muted"> · {a.product.size}</span> : null}
              </span>
              <span className="order-row__qty num">×{a.count}</span>
            </li>
          ))}
        </ul>
      </section>
    </>
  );
}

/** Order for a list-only Agent, and Demo mode's shopping list: one search link per line. */
function StoreListView({ list, demo }: { list: StoreList; demo: boolean }) {
  return (
    <>
      <div className="order__summary card">
        <p className="order__store">
          <Icon name="store" size={22} /> {list.store?.name ?? "Instacart"}
        </p>
        {demo ? (
          <p className="muted">Here is your Store list for this week's demo recipes. Each line opens its Instacart search, so you shop and pay on Instacart yourself.</p>
        ) : (
          <>
            <p className="muted">Your Agent can't fill an Instacart cart, so here is your Store list. Each line opens its Instacart search.</p>
            <Note />
          </>
        )}
      </div>
      <section className="order__section" aria-label="Store list">
        <h2 className="order__heading">
          Store list <span className="order__count num">{list.items.length}</span>
        </h2>
        <ul className="order__list card">
          {list.items.map((i) => (
            <li key={i.lineId} className="order-row">
              <span className="order-row__body">
                <span className="order-row__name">{i.name}</span>
              </span>
              <span className="order-row__qty num">{i.quantityLabel}</span>
              <SearchLink label={i.searchPhrase} url={i.searchUrl} />
            </li>
          ))}
        </ul>
      </section>
    </>
  );
}

function CartSheet({ job, onAnswer, busy }: { job: Job; onAnswer: (a: CartAnswer) => void; busy: boolean }) {
  const q = job.question;
  if (!q) return null;
  return (
    <Sheet label="Your cart already has items" onClose={() => !busy && onAnswer("cancel")}>
      <h2 className="order__heading">Your cart already has {q.itemCount === 1 ? "1 item" : `${q.itemCount} items`}</h2>
      <ul className="order__cart">
        {q.items.map((name, i) => (
          <li key={`${i}-${name}`}>{name}</li>
        ))}
        {q.itemCount > q.items.length ? <li className="muted">and {q.itemCount - q.items.length} more</li> : null}
      </ul>
      <p className="muted">Nothing is added until you choose.</p>
      <div className="order__choices">
        <button type="button" className="btn btn--primary btn--block" disabled={busy} onClick={() => onAnswer("keep_items")}>
          Keep them and add my box
        </button>
        <button type="button" className="btn btn--secondary btn--block" disabled={busy} onClick={() => onAnswer("empty_cart")}>
          Empty my cart first
        </button>
        <button type="button" className="btn btn--ghost btn--block" disabled={busy} onClick={() => onAnswer("cancel")}>
          Stop
        </button>
      </div>
    </Sheet>
  );
}

function FillView({ week, storeName, held }: { week: WeekId; storeName: string; held: boolean }) {
  const { order, jobs, settings } = useAdapters();
  const previous = useAsync(() => order.getResult(week), [week]);
  const [job, setJob] = useState<Job | null>(null);
  const [error, setError] = useState<{ text: string; retry: () => void } | null>(null);
  const [busy, setBusy] = useState(false);
  const [pollErrors, setPollErrors] = useState(0);
  const alive = useRef(true);
  // Set again on mount: StrictMode (debug builds) mounts, cleans up and mounts again.
  useEffect(() => {
    alive.current = true;
    return () => void (alive.current = false);
  }, []);
  const { reload, setData: setResult } = previous;
  // Take the Job's latest state; a finished Order shows its saved result and, the first time, lands the person on
  // Instacart to review and pay.
  const take = (next: Job) => {
    if (!alive.current) return;
    setJob(next);
    setError(null);
    setPollErrors(0);
    saveJob(week, FINAL.has(next.status) ? null : next.id);
    if (next.status !== "done") return;
    order.getResult(week).then(
      (r) => {
        // Claimed only once there is a link to open, so a failed read doesn't use up the one automatic open.
        if (r?.checkoutUrl && firstOpen(next.id)) {
          setAsking(week, true);
          void settings.openExternal(r.checkoutUrl);
        }
        if (alive.current) setResult(r);
      },
      () => alive.current && reload(),
    );
  };

  // An Order started before leaving the screen: pick it up again.
  useEffect(() => {
    const id = savedJob(week);
    if (id) jobs.get(id).then(take, () => saveJob(week, null));
  }, [week, jobs]);

  // Poll the running Order about once a second until it is final or waits on the person; a failed poll tries
  // again a little later, so the Order is never lost from view while it runs.
  useEffect(() => {
    if (!job || FINAL.has(job.status) || job.status === "waiting_for_you") return;
    const t = setTimeout(
      () => {
        jobs.get(job.id).then(take, (e: unknown) => {
          if (!alive.current) return;
          setError({ text: `Can't see the Order's progress: ${message(e)}`, retry: () => {
              setError(null);
              setPollErrors(0);
            } });
          setPollErrors((n) => n + 1);
        });
      },
      Math.min(POLL_MS * 2 ** pollErrors, POLL_MAX_MS),
    );
    return () => clearTimeout(t);
  }, [job, jobs, pollErrors]);

  const run = (p: Promise<Job>, retry: () => void) => {
    setBusy(true);
    setError(null);
    p.then(
      (next) => take(next),
      (e: unknown) => alive.current && setError({ text: message(e), retry }),
    ).finally(() => alive.current && setBusy(false));
  };
  const start = () => {
    if (held) return;
    run(order.start(week), start);
  };
  const answer = (a: CartAnswer) => {
    if (!job) return;
    const again = () => answer(a);
    run(order.answer(job.id, a), again);
  };

  const running = job && !FINAL.has(job.status);
  const result = previous.data;

  return (
    <>
      {error ? <ErrorState message={error.text} onRetry={error.retry} /> : null}
      {job?.status === "failed" ? (
        <p className="notice notice--danger">
          <Icon name="alert" size={18} />
          <span className="notice__body">{job.error ?? "The Order stopped."}</span>
        </p>
      ) : null}
      {job?.status === "cancelled" ? (
        <p className="notice notice--info">
          <Icon name="info" size={18} />
          <span className="notice__body">{job.error ?? job.stepLabel}</span>
        </p>
      ) : null}

      {running ? (
        <div className="order__summary card" role="status">
          <p className="order__store">
            <span className="spinner" aria-hidden /> {job.stepLabel}
          </p>
          {job.progress ? (
            <progress className="order__progress" max={job.progress.total} value={job.progress.done} aria-label="Order progress" />
          ) : null}
          <Note />
        </div>
      ) : (
        <div className="order__bar">
          <button type="button" className="btn btn--primary btn--block order__fill" onClick={start} disabled={busy || held}>
            <Icon name="basket" size={22} /> {result ? `Fill my ${storeName} cart again` : `Fill my ${storeName} cart`}
          </button>
        </div>
      )}

      {job?.status === "waiting_for_you" ? <CartSheet job={job} onAnswer={answer} busy={busy} /> : null}

      {previous.loading && !result ? <Spinner label="Loading your last Order" /> : null}
      {result && !running ? <ResultView result={result} /> : null}
      {!result && !running && !previous.loading ? <Note /> : null}
    </>
  );
}

function ListView({ week, demo }: { week: WeekId; demo: boolean }) {
  const { order } = useAdapters();
  const list = useAsync(() => order.storeList(week), [week]);
  if (list.loading && !list.data) return <Spinner label="Building your Store list" />;
  if (list.error || !list.data) return <ErrorState message={list.error ?? "No Store list."} onRetry={list.reload} />;
  return <StoreListView list={list.data} demo={demo} />;
}

/** Marks the week Ordered (or not) through the core, and hands the new summary up. */
function useMarkOrdered(week: WeekId, onMarked: (w: WeekSummary) => void) {
  const { menu } = useAdapters();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const mark = () => {
    setBusy(true);
    setError(null);
    menu.markOrdered(week, true).then(
      (w) => {
        setAsking(week, false);
        onMarked(w);
      },
      (e: unknown) => {
        setError(message(e));
        setBusy(false);
      },
    );
  };
  return { mark, busy, error };
}

/** "Did you place this order?", on the visit after a week's checkout link opened, until answered Yes. `label` names
 *  the week when it isn't the one on screen (the person came back after that week ended, say). */
function PlacedPrompt({ week, label, onMarked, onNotYet }: { week: WeekId; label: string | null; onMarked: (w: WeekSummary) => void; onNotYet: () => void }) {
  const { mark, busy, error } = useMarkOrdered(week, onMarked);
  return (
    <section className="order__summary order__placed card" aria-labelledby="order-placed">
      <h2 id="order-placed" className="order__heading">
        Did you place this order?
      </h2>
      {label ? <p className="order__store">Your Order for {label}</p> : null}
      <p className="muted">HelloFork can't see Instacart's checkout. If you placed this Order on Instacart, say so and the week moves to Past weeks.</p>
      {error ? (
        <p className="notice notice--danger" role="alert">
          <Icon name="alert" size={18} />
          <span className="notice__body">{error}</span>
        </p>
      ) : null}
      <div className="order__choices order__choices--row">
        <button type="button" className="btn btn--primary" disabled={busy} onClick={mark}>
          <Icon name="check" size={20} /> Yes, I placed it
        </button>
        <button type="button" className="btn btn--secondary" disabled={busy} onClick={onNotYet}>
          Not yet
        </button>
      </div>
    </section>
  );
}

/** The bottom of the Order in every mode: "Mark as ordered", or the week's Ordered mark. */
function OrderedBar({ week, ordered, onMarked }: { week: WeekId; ordered: boolean; onMarked: (w: WeekSummary) => void }) {
  const { mark, busy, error } = useMarkOrdered(week, onMarked);
  if (ordered)
    return (
      <p className="notice notice--ok order__ordered" role="status">
        <Icon name="check" size={18} />
        <span className="notice__body">
          You marked this week as ordered. <a href={href({ screen: "past-weeks" })}>See it in Past weeks</a>
        </span>
      </p>
    );
  return (
    <section className="order__section order__mark" aria-label="Mark as ordered">
      <p className="muted">Placed this Order on Instacart? Mark the week as ordered and it moves to Past weeks.</p>
      {error ? (
        <p className="notice notice--danger" role="alert">
          <Icon name="alert" size={18} />
          <span className="notice__body">{error}</span>
        </p>
      ) : null}
      <button type="button" className="btn btn--secondary btn--block" disabled={busy} onClick={mark}>
        <Icon name="check" size={20} /> Mark as ordered
      </button>
    </section>
  );
}

/** The Order for a week: held while a pick isn't in the Box, then the fill button or the Store list, and the week's
 *  Ordered mark. */
function OrderBody({
  week,
  full,
  demo,
  storeName,
  ordered,
  asked,
  onMarked,
}: {
  week: WeekId;
  full: boolean;
  demo: boolean;
  storeName: string;
  ordered: boolean;
  /** "Did you place this order?" is up top for this week: no second button for the same thing. */
  asked: boolean;
  onMarked: (w: WeekSummary) => void;
}) {
  const { order } = useAdapters();
  const box = useAsync(() => order.getBox(week), [week]);
  const { setData: setBox } = box;
  const hold = usePickHold(week, box.data?.recipeIds, () => {
    order.getBox(week).then(setBox, () => {});
  });
  const held = hold.held || !!box.error;
  const missing = hold.writing.length + hold.failed.length;
  return (
    <>
      {box.error ? <ErrorState message={`Can't check your box: ${box.error}`} onRetry={box.reload} /> : null}
      <PickHoldNotice hold={hold} week={week} />
      {missing ? (
        <p>
          <a className="btn btn--secondary" href={href({ screen: "box", week })}>
            <Icon name="back" size={18} /> Back to your box
          </a>
        </p>
      ) : null}
      {!hold.ready && !hold.error && !box.error ? (
        <Spinner label="Checking your recipes" />
      ) : full ? (
        <FillView week={week} storeName={storeName} held={held} />
      ) : !held ? (
        <ListView week={week} demo={demo} />
      ) : null}
      {/* Whatever holds the Order, the person may still have placed it on Instacart. */}
      {(hold.ready || box.error) && !asked ? <OrderedBar week={week} ordered={ordered} onMarked={onMarked} /> : null}
    </>
  );
}

/** The Order screen for a week, or this week when the route names none. */
export function OrderScreen({ week }: { week?: WeekId }) {
  const { menu, settings } = useAdapters();
  const weeks = useAsync(() => menu.listWeeks(), []);
  // Past weeks list every Ordered week (and every past one), the tabs this week and the next two: together they
  // know whether any week the screen can show, or ask about, is Ordered.
  const past = useAsync(() => menu.listPastWeeks(), []);
  const prefs = useAsync(() => settings.get(), []);
  const current = week ?? weeks.data?.find((w) => w.kind === "current")?.id ?? weeks.data?.[0]?.id;
  // Summaries from "Did you place this order?" and "Mark as ordered" during this visit, over the listed ones.
  const [marked, setMarked] = useState<Record<WeekId, WeekSummary>>({});
  const summaryOf = (id: WeekId): WeekSummary | undefined =>
    marked[id] ?? weeks.data?.find((w) => w.id === id) ?? past.data?.find((p) => p.week.id === id)?.week;
  const onMarked = (w: WeekSummary) => setMarked((m) => ({ ...m, [w.id]: w }));
  const summary = current ? summaryOf(current) : undefined;
  const label = summary?.label;
  // The weeks waiting for "Did you place this order?", read once per visit: a link that opens during this visit asks
  // on the next one. The question is for any such week, not only the one on screen: the person may come back after
  // that week ended, when the Order screen opens on the next one.
  const [asking] = useState(askingWeeks);
  const [notYet, setNotYet] = useState<WeekId[]>([]);
  const known = !past.loading || !!past.error;
  const askWeek = known ? asking.find((w) => !notYet.includes(w) && !summaryOf(w)?.ordered) : undefined;
  // Weeks already Ordered (marked elsewhere) stop waiting for the question.
  useEffect(() => {
    if (known) for (const w of asking) if (summaryOf(w)?.ordered) setAsking(w, false);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [known, asking, marked, weeks.data, past.data]);
  const s = prefs.data;
  // Demo mode never fills a cart nor opens Instacart: its Order is the Store list, whatever its reach says.
  const full = !!s?.agent && s.agent !== "demo" && s.reach?.agent === s.agent && s.reach.reach === "full_cart_fill" && !!s.store;

  let body;
  if (weeks.error) body = <ErrorState message={weeks.error} onRetry={weeks.reload} />;
  else if (prefs.error) body = <ErrorState message={prefs.error} onRetry={prefs.reload} />;
  else if (!current || !s || !known) body = <Spinner label="Loading your Order" />;
  else
    body = (
      <OrderBody
        key={current}
        week={current}
        full={full}
        demo={s.agent === "demo"}
        storeName={s.store?.name ?? "Instacart"}
        ordered={!!summary?.ordered}
        asked={askWeek === current}
        onMarked={onMarked}
      />
    );

  return (
    <section className="order" aria-labelledby="screen-title">
      <header className="order__head">
        <h1 id="screen-title">Checkout</h1>
        {label ? <p className="order__week">{label}</p> : null}
      </header>
      {askWeek && s ? (
        <PlacedPrompt
          key={`ask-${askWeek}`}
          week={askWeek}
          label={askWeek === current ? null : (summaryOf(askWeek)?.label ?? askWeek)}
          onMarked={onMarked}
          onNotYet={() => setNotYet((n) => [...n, askWeek])}
        />
      ) : null}
      {body}
    </section>
  );
}
