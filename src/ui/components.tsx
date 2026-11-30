import { useCallback, useEffect, useState, type ReactNode } from "react";
import type { Photo as PhotoData, Route } from "../contract";
import { goBack, href } from "../lib/router";
import { Icon } from "./Icon";

// The UI kit, lifted from the earlier recipe-video project: app bar, stepper, switch, spinner, error state, photo, data hook.

export function useScrolled(threshold = 4) {
  const [scrolled, setScrolled] = useState(false);
  useEffect(() => {
    // Only touch React state when the threshold is crossed, not on every scroll event.
    let last: boolean | null = null;
    const on = () => {
      const now = window.scrollY > threshold;
      if (now !== last) {
        last = now;
        setScrolled(now);
      }
    };
    on();
    window.addEventListener("scroll", on, { passive: true });
    return () => window.removeEventListener("scroll", on);
  }, [threshold]);
  return scrolled;
}

/** HelloFork's wordmark: a fork glyph and the name. Our own mark, not a copy of anyone's logo. */
export function Wordmark() {
  return (
    <a className="wordmark" href={href({ screen: "menu" })} aria-label="HelloFork home">
      <span className="wordmark__tile" aria-hidden>
        <Icon name="fork" size={20} />
      </span>
      <span className="wordmark__text">
        Hello<span className="wordmark__accent">Fork</span>
      </span>
    </a>
  );
}

/** A screen's top bar: back, title, an action on the right. */
export function AppBar({ title, back, right }: { title?: string; back?: Route | true; right?: ReactNode }) {
  const scrolled = useScrolled();
  return (
    <header className={`appbar${scrolled ? " appbar--scrolled" : ""}`}>
      {back ? (
        <button className="icon-btn" aria-label="Back" onClick={() => goBack(back === true ? undefined : back)}>
          <Icon name="back" size={24} />
        </button>
      ) : (
        <span className="appbar__spacer" />
      )}
      <div className="appbar__title">{title}</div>
      {right ?? <span className="appbar__spacer" />}
    </header>
  );
}

export function Stepper({ label, value, min, max, onChange }: { label: string; value: number; min: number; max: number; onChange: (v: number) => void }) {
  return (
    <div className="stepper" role="group" aria-label={label}>
      <button type="button" className="stepper__btn" aria-label={`Fewer ${label.toLowerCase()}`} disabled={value <= min} onClick={() => onChange(value - 1)}>
        <Icon name="minus" />
      </button>
      <output className="stepper__value" aria-live="polite">
        {value}
      </output>
      <button type="button" className="stepper__btn" aria-label={`More ${label.toLowerCase()}`} disabled={value >= max} onClick={() => onChange(value + 1)}>
        <Icon name="plus" />
      </button>
    </div>
  );
}

export function Switch({ checked, onChange, label }: { checked: boolean; onChange: (v: boolean) => void; label: string }) {
  return <button type="button" role="switch" className="switch" aria-checked={checked} aria-label={label} onClick={() => onChange(!checked)} />;
}

export function Spinner({ label }: { label?: string }) {
  return <span className="spinner" role={label ? "status" : undefined} aria-label={label} />;
}

export function ErrorState({ message, onRetry }: { message: string; onRetry?: () => void }) {
  return (
    <div className="notice notice--danger" role="alert">
      <Icon name="alert" />
      <div className="notice__body">
        <strong>Something went wrong.</strong> {message}
        {onRetry ? (
          <div className="notice__actions">
            <button className="btn btn--secondary" onClick={onRetry}>
              <Icon name="refresh" size={18} /> Try again
            </button>
          </div>
        ) : null}
      </div>
    </div>
  );
}

/** A dish photo with its credit, and a calm fallback when there is none. `src` comes from `photos.src(photo)`. */
export function Photo({ photo, src, alt, className, credit = false }: { photo: PhotoData | null; src: string | null; alt: string; className: string; credit?: boolean }) {
  const [failed, setFailed] = useState(false);
  if (!photo || !src || failed) {
    return (
      <div className={`${className} photo--empty`} role="img" aria-label={alt}>
        <Icon name="fork" size={32} />
      </div>
    );
  }
  return (
    <figure className={`photo ${className}`}>
      <img src={src} alt={alt} loading="lazy" onError={() => setFailed(true)} />
      {credit && photo.credit ? (
        <figcaption className="photo__credit">
          {photo.creditUrl ? (
            <a href={photo.creditUrl} target="_blank" rel="noreferrer">
              {photo.credit}
            </a>
          ) : (
            photo.credit
          )}
        </figcaption>
      ) : null}
    </figure>
  );
}

type AsyncState<T> = { data: T | null; error: string | null; loading: boolean };

/** Minimal data hook: load on mount and when deps change, with reload. */
export function useAsync<T>(fn: () => Promise<T>, deps: unknown[]): AsyncState<T> & { reload: () => void; setData: (d: T) => void } {
  const [state, setState] = useState<AsyncState<T>>({ data: null, error: null, loading: true });
  const [tick, setTick] = useState(0);
  useEffect(() => {
    let live = true;
    setState((s) => ({ ...s, loading: true, error: null }));
    fn().then(
      (data) => live && setState({ data, error: null, loading: false }),
      (e: unknown) => live && setState({ data: null, error: e instanceof Error ? e.message : String(e), loading: false }),
    );
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [...deps, tick]);
  const reload = useCallback(() => setTick((t) => t + 1), []);
  const setData = useCallback((data: T) => setState({ data, error: null, loading: false }), []);
  return { ...state, reload, setData };
}
