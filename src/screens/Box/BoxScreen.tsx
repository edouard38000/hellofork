// The Box (ticket #7): every ingredient of the week's picks, merged and scaled in the Rust core (order.getBox),
// Order lines first, Pantry items apart. A tick marks a line on the checklist (order.setChecked); "Have it" moves
// a line to the Pantry and "Add to order" moves it back (order.setPantry). Laid out like a meal-kit service's ingredient
// list: a big round tick, the ingredient's icon and name (ticket #104), the amount on the right.
import { useRef, useState } from "react";
import type { Box, BoxLine, WeekId } from "../../contract";
import { isPhone, useAdapters } from "../../adapters";
import { formatAmount } from "../../lib/format";
import { PRICE_SOURCE, REAL_TOTAL_NOTE, estimateWord, usd } from "../../lib/price";
import { href } from "../../lib/router";
import { Icon } from "../../ui/Icon";
import { ErrorState, Spinner, useAsync } from "../../ui/components";
import { FoodIcon } from "../../ui/pictures";
import { PickHoldNotice, usePickHold } from "./pickHold";
import { BoxRecipes } from "./BoxRecipes";
import "./box.css";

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
        <span className="box-row__name">
          <FoodIcon name={line.icon} size={30} />
          {line.name}
        </span>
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
  const { order } = useAdapters();
  const box = useAsync(() => order.getBox(week), [week]);
  // One change at a time, and only the latest answer counts.
  const [pending, setPending] = useState(false);
  const seq = useRef(0);
  const { setData: setBox } = box;
  // The poll leaves the screen as it is on an error, and skips a turn while a tick or Pantry move is on its way.
  const busy = useRef(false);
  busy.current = pending;
  // Picks whose full Recipe is still being written join the Box once they are: until then the Box polls, and the
  // Order waits (the core refuses it too). A pick whose Recipe failed stays out too, with no polling, until the
  // person tries again or swaps it on the Menu.
  const hold = usePickHold(week, box.data?.recipeIds, () => {
    if (busy.current) return;
    const mine = seq.current;
    order.getBox(week).then(
      (next) => mine === seq.current && !busy.current && setBox(next),
      () => {},
    );
  });
  const writing = hold.writing.length;
  const failed = hold.failed.length;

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
    const names = line.recipeIds.map((id) => hold.titles.get(id)).filter(Boolean) as string[];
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

      {/* Ticket #107: the core's Price estimate of the Order lines, never a real price. */}
      {data.priceEstimate ? (
        <p className="box__price" aria-label="Price estimate">
          <span>
            <strong className="num">{usd(data.priceEstimate.totalUsd)}</strong> for the week ·{" "}
            <span className="num">{usd(data.priceEstimate.perServingUsd)}</span> per serving · {estimateWord(data.priceEstimate)}
          </span>
          <span className="muted box__price-note">
            {PRICE_SOURCE} Pantry items count once you add them to your order. {REAL_TOTAL_NOTE}
          </span>
        </p>
      ) : null}

      <PickHoldNotice hold={hold} week={week} />

      <BoxRecipes recipeIds={data.recipeIds} titles={hold.titles} people={data.people} week={week} />

      <section className="box__section" aria-labelledby="box-order">
        <h2 id="box-order" className="box__heading">
          In your order <span className="box__count num">{orderLines.length}</span>
        </h2>
        {orderLines.length ? (
          <ul className="box__list card">{orderLines.map(row)}</ul>
        ) : hold.held ? null : (
          <p className="muted">Nothing to buy: every item is in your Pantry.</p>
        )}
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
        ) : hold.held ? (
          <button type="button" className="btn btn--primary btn--block box__order" disabled>
            <Icon name="basket" size={22} /> Checking your recipes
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
