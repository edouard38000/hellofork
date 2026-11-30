// The onboarding step layout, after a meal-kit service's sign-up funnel: a stage progress bar on top, one big question,
// the answers as large cards, and a sticky bottom bar with Back and the green Next button.
import type { ReactNode } from "react";
import { Icon } from "../../ui/Icon";
import { Spinner } from "../../ui/components";
import "./onboarding.css";

export const ONBOARDING_STAGES = ["Welcome", "Your AI", "Instacart", "Store"] as const;
export type OnboardingStage = (typeof ONBOARDING_STAGES)[number];

export function OnboardingStep({
  stage,
  title,
  lead,
  children,
  onBack,
  next,
  aside,
}: {
  stage: OnboardingStage;
  title: string;
  lead?: ReactNode;
  children: ReactNode;
  onBack?: () => void;
  /** The primary button in the bottom bar. */
  next?: { label: string; onClick: () => void; disabled?: boolean; busy?: boolean };
  /** A side panel on wide screens (a meal-kit service's mint "what's waiting for you" card). */
  aside?: ReactNode;
}) {
  const current = ONBOARDING_STAGES.indexOf(stage);
  return (
    <div className="onb">
      <ol className="onb-progress" aria-label="Sign-up steps">
        {ONBOARDING_STAGES.map((s, i) => (
          <li key={s} className={i < current ? "is-done" : i === current ? "is-current" : undefined} aria-current={i === current ? "step" : undefined}>
            <span className="onb-progress__bar" aria-hidden />
            <span className="onb-progress__label">{s}</span>
          </li>
        ))}
      </ol>
      <div className={`onb-body${aside ? " onb-body--aside" : ""}`}>
        <section className="onb-main" aria-labelledby="onb-title">
          <h1 id="onb-title">{title}</h1>
          {lead ? <p className="onb-lead">{lead}</p> : null}
          {children}
        </section>
        {aside ? <aside className="onb-aside">{aside}</aside> : null}
      </div>
      {onBack || next ? (
        <div className="onb-bar">
          <div className="onb-bar__inner">
            {onBack ? (
              <button type="button" className="btn btn--ghost onb-bar__back" onClick={onBack}>
                <Icon name="back" size={20} /> Back
              </button>
            ) : (
              <span />
            )}
            {next ? (
              <button type="button" className="btn btn--primary onb-bar__next" onClick={next.onClick} disabled={next.disabled || next.busy}>
                {next.busy ? <Spinner /> : null}
                {next.label}
              </button>
            ) : null}
          </div>
        </div>
      ) : null}
    </div>
  );
}

/** A big selectable answer card (radio semantics), like a meal-kit service's funnel answers. */
export function ChoiceCard({
  selected,
  onSelect,
  title,
  subtitle,
  status,
  media,
  name,
}: {
  selected: boolean;
  onSelect: () => void;
  title: string;
  subtitle?: ReactNode;
  status?: ReactNode;
  media?: ReactNode;
  /** The radio group's name. */
  name: string;
}) {
  return (
    <label className={`choice${selected ? " is-selected" : ""}`}>
      <input type="radio" name={name} className="visually-hidden" checked={selected} onChange={onSelect} />
      {media ? <span className="choice__media">{media}</span> : null}
      <span className="choice__text">
        <span className="choice__title">{title}</span>
        {subtitle ? <span className="choice__subtitle">{subtitle}</span> : null}
        {status ? <span className="choice__status">{status}</span> : null}
      </span>
      <span className="choice__check" aria-hidden>
        {selected ? <Icon name="check" size={18} /> : null}
      </span>
    </label>
  );
}

/** A command the person can copy, in a monospace box. */
export function CommandBox({ command }: { command: string }) {
  return (
    <div className="command-box">
      <code>{command}</code>
      <button type="button" className="icon-btn" aria-label="Copy the command" onClick={() => void navigator.clipboard?.writeText(command)}>
        <Icon name="copy" size={20} />
      </button>
    </div>
  );
}
