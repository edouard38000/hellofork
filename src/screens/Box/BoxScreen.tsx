// The Box (ticket #7): every ingredient of the week's picks, merged and scaled in the Rust core (order.getBox),
// Order lines first, Pantry items apart. A tick marks a line on the checklist (order.setChecked); "Have it" moves
// a line to the Pantry and "Add to order" moves it back (order.setPantry). Laid out like a meal-kit service's ingredient
// list: a big round tick, the name, the amount on the right.
import { useEffect, useRef, useState } from "react";
import type { Box, BoxLine, WeekId } from "../../contract";
import { isPhone, useAdapters } from "../../adapters";
import { formatAmount } from "../../lib/format";
import { href } from "../../lib/router";
import { Icon } from "../../ui/Icon";
import { ErrorState, Spinner, useAsync } from "../../ui/components";
import "./box.css";

const WRITING_POLL_MS = 4000;

/** The amount a line shows: the merged amount, or "to taste". */
export function lineAmount(line: BoxLine): string {
  return formatAmount(line.amount, line.unit);
}

function Row({ line, recipes, onCheck, onPantry, busy }: { line: BoxLine; recipes: string; onCheck: () => void; onPantry: () => void; busy: boolean }) {
  return (
    <li className={`box-row${line.checked ? " box-row--checked" : ""}`}>
      <button type="button" className="box-row__tick" role="checkbox" aria-checked={line.checked} aria-label={`Got ${line.name}`} onClick={onCheck} disabled={busy}>
        {line.checked ? <Icon name="check" size={22} /> : null}
      </button>
      <div className="box-row__body">
        <span className="box-row__name">{line.name}</span>
        <span className="box-row__meta">
          {recipes}
          {!line.pantry && line.needs ? <span className="box-row__needs"> · check {line.needs} on Instacart</span> : null}
        </span>
      </div>
      <span className="box-row__amount num">{lineAmount(line)}</span>
      <button
        type="button"
        className={`btn ${line.pantry ? "btn--secondary" : "btn--ghost"} box-row__move`}
        aria-label={line.pantry ? `Add ${line.name} to order` : `Have ${line.name}: move to Pantry`}
        onClick={onPantry}
        disabled={busy}
      >
        {line.pantry ? (
          <>
            <Icon name="plus" size={18} /> Add to order
          </>
        ) : (
          <>
            <Icon name="jar" size={18} /> Have it
          </>
        )}
      </button>
    </li>
  );
}

function BoxView({ week }: { week: WeekId }) {
  const { order, menu } = useAdapters();
  const box = useAsync(() => order.getBox(week), [week]);
  // One change at a time, and only the latest answer counts.
  const [pending, setPending] = useState(false);
  const seq = useRef(0);
  const menuInfo = useAsync(
    () =>
      menu.getMenu(week).then((m) => ({
        titles: new Map(m.cards.map((c) => [c.id, c.title])),
        status: new Map(m.cards.map((c) => [c.id, c.recipeStatus])),
        picks: m.picks,
      })),
    [week],
  );
  // Picks whose full Recipe is still being written join the Box once they are: until then the Box polls, and the
  // Order waits (the core refuses it too).
  // A pick whose Recipe failed stays out too, with no polling: the person swaps it or writes it again on the Menu.
  const missing = box.data && menuInfo.data ? menuInfo.data.picks.filter((id) => !box.data!.recipeIds.includes(id)) : [];
  const failed = missing.filter((id) => menuInfo.data?.status.get(id) === "failed").length;
  const writing = missing.length - failed;
  const { setData: setBox } = box;
  const { setData: setMenuInfo } = menuInfo;
  // The poll leaves the screen as it is on an error, and skips a turn while a tick or Pantry move is on its way.
  const busy = useRef(false);
  busy.current = pending;
  useEffect(() => {
    if (!writing) return;
    const t = setInterval(() => {
      if (busy.current) return;
      const mine = seq.current;
      order.getBox(week).then(
        (next) => mine === seq.current && !busy.current && setBox(next),
        () => {},
      );
      menu
        .getMenu(week)
        .then(
          (m) =>
            setMenuInfo({
              titles: new Map(m.cards.map((c) => [c.id, c.title])),
              status: new Map(m.cards.map((c) => [c.id, c.recipeStatus])),
              picks: m.picks,
            }),
          () => {},
        );
    }, WRITING_POLL_MS);
    return () => clearInterval(t);
  }, [writing, week, order, menu, setBox, setMenuInfo]);

  if (box.loading && !box.data) return <Spinner label="Loading your box" />;
  if (box.error || !box.data) return <ErrorState message={box.error ?? "No box."} onRetry={box.reload} />;
  const data: Box = box.data;

  const update = (p: Promise<Box>) => {
    const mine = ++seq.current;
    setPending(true);
    p.then(
      (next) => mine === seq.current && box.setData(next),
      () => mine === seq.current && box.reload(),
    ).finally(() => mine === seq.current && setPending(false));
  };
  const usedIn = (line: BoxLine) => {
    const names = line.recipeIds.map((id) => menuInfo.data?.titles.get(id)).filter(Boolean) as string[];
    if (names.length) return names.join(" · ");
    return line.recipeIds.length === 1 ? "1 recipe" : `${line.recipeIds.length} recipes`;
  };
  const orderLines = data.lines.filter((l) => !l.pantry);
  const pantry = data.lines.filter((l) => l.pantry);
  const got = orderLines.filter((l) => l.checked).length;
  const row = (line: BoxLine) => (
    <Row
      key={line.id}
      line={line}
      recipes={usedIn(line)}
      busy={box.loading || pending}
      onCheck={() => update(order.setChecked(week, line.id, !line.checked))}
      onPantry={() => update(order.setPantry(week, line.id, !line.pantry))}
    />
  );

  return (
    <>
      <p className="box__summary">
        <span className="badge badge--green">
          <Icon name="people" size={16} /> {data.people} people
        </span>
        <span className="badge">{data.recipeIds.length === 1 ? "1 recipe" : `${data.recipeIds.length} recipes`}</span>
        <span className="badge">
          {got} of {orderLines.length} ticked
        </span>
      </p>

      {writing ? (
        <p className="notice box__writing" role="status">
          <Spinner /> {writing === 1 ? "1 picked recipe is" : `${writing} picked recipes are`} still being written. {writing === 1 ? "Its" : "Their"} ingredients join your box when {writing === 1 ? "it's" : "they're"} ready.
        </p>
      ) : null}
      {failed ? (
        <p className="notice notice--warn" role="alert">
          {failed === 1 ? "1 picked recipe" : `${failed} picked recipes`} couldn't be written, so {failed === 1 ? "its" : "their"} ingredients aren't in your box. Swap {failed === 1 ? "it" : "them"} or write {failed === 1 ? "it" : "them"} again on the{" "}
          <a href={href({ screen: "menu", week })}>Menu</a>.
        </p>
      ) : null}

      <section className="box__section" aria-labelledby="box-order">
        <h2 id="box-order" className="box__heading">
          In your order <span className="box__count num">{orderLines.length}</span>
        </h2>
        {orderLines.length ? <ul className="box__list card">{orderLines.map(row)}</ul> : <p className="muted">Nothing to buy: every item is in your Pantry.</p>}
      </section>

      <section className="box__section" aria-labelledby="box-pantry">
        <h2 id="box-pantry" className="box__heading">
          Pantry items <span className="box__count num">{pantry.length}</span>
        </h2>
        <p className="muted box__hint">You likely have these at home. They stay out of your order unless you add them.</p>
        {pantry.length ? <ul className="box__list box__list--pantry card">{pantry.map(row)}</ul> : null}
      </section>

      {isPhone() ? (
        // The Phone companion is the shopping checklist; the Order runs on the computer.
        <p className="muted box__phone-note">Order these items from HelloFork on your computer.</p>
      ) : (
      <div className="box__bar">
        {writing ? (
          <button type="button" className="btn btn--primary btn--block box__order" disabled>
            <Icon name="basket" size={22} /> Waiting for {writing === 1 ? "1 recipe" : `${writing} recipes`}
          </button>
        ) : failed ? (
          <button type="button" className="btn btn--primary btn--block box__order" disabled>
            <Icon name="basket" size={22} /> {failed === 1 ? "1 recipe" : `${failed} recipes`} missing
          </button>
        ) : orderLines.length ? (
          <a className="btn btn--primary btn--block box__order" href={href({ screen: "order", week })}>
            <Icon name="basket" size={22} /> Order {orderLines.length} items on Instacart
          </a>
        ) : (
          <button type="button" className="btn btn--primary btn--block box__order" disabled>
            <Icon name="basket" size={22} /> Nothing to order
          </button>
        )}
      </div>
      )}
    </>
  );
}

/** The Box screen for a week, or this week when the route names none. */
export function BoxScreen({ week }: { week?: WeekId }) {
  const { menu } = useAdapters();
  const weeks = useAsync(() => menu.listWeeks(), []);
  const current = week ?? weeks.data?.find((w) => w.kind === "current")?.id ?? weeks.data?.[0]?.id;
  const label = weeks.data?.find((w) => w.id === current)?.label;
  return (
    <section className="box" aria-labelledby="screen-title">
      <header className="box__head">
        <h1 id="screen-title">Your box</h1>
        {label ? <p className="box__week">{label}</p> : null}
      </header>
      {current ? <BoxView week={current} /> : weeks.error ? <ErrorState message={weeks.error} onRetry={weeks.reload} /> : <Spinner label="Loading your weeks" />}
    </section>
  );
}
