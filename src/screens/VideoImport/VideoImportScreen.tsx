// Video import (ticket #12): paste a Reel, TikTok or YouTube link, watch the import's steps, get a Recipe on the
// week's Menu. The progress rows are adapted from the earlier recipe-video project's Ingest screen. videoImport.start returns a Job; the
// screen polls jobs.get about once a second until it is final (done, no_recipe, failed). Once done, "Add to my Box"
// (ticket #111, videoImport.addToBox) also picks the recipe into that week's Box; a full Box offers a swap, as the
// Menu's Plan size does. "See the Menu" stays next to it. A recipe with food the person avoids is added all the same,
// because they chose the video, and the screen says what it contains.
import { useEffect, useRef, useState, type FormEvent } from "react";
import { CoreError, FINAL_JOB_STATUSES, type AddToBox, type Job, type JobStatus, type RecipeId, type WeekId, type WeekSummary } from "../../contract";
import { useAdapters } from "../../adapters";
import { href } from "../../lib/router";
import { Icon, type IconName } from "../../ui/Icon";
import { ErrorState, Spinner, useAsync } from "../../ui/components";
import { RecipeWarnings } from "../Recipe/recipeShared";
import "./video-import.css";

const POLL_MS = 1000;
const POLL_MAX_MS = 8000;
const FINAL = new Set<JobStatus>(FINAL_JOB_STATUSES);

type RowState = "waiting" | "active" | "done";

/** The import's steps, in the core's order, with the core's step labels (`STEP_LABELS` in
 * crates/hellofork-core/src/video/mod.rs). */
const ROWS: { status: JobStatus; label: string; hint: string; icon: IconName }[] = [
  { status: "downloading", label: "Fetching the video", hint: "The video, its caption and the creator's comments", icon: "link" },
  { status: "reading", label: "Picking the key frames", hint: "Frames at every cut, the opening and the last shot", icon: "screen" },
  { status: "writing", label: "Writing the recipe", hint: "Your AI reads the caption, comments and frames, in US units", icon: "caption" },
];

/** Which row is running for a Job: -1 before the first, ROWS.length once it ended. Exported for tests. */
export function activeRow(status: JobStatus): number {
  if (status === "queued") return -1;
  const i = ROWS.findIndex((r) => r.status === status);
  return i >= 0 ? i : ROWS.length;
}

/** The link's site, for the history list ("instagram.com/reel/…"). */
export function shortLink(url: string | null): string {
  return (url ?? "").replace(/^https?:\/\/(www\.|m\.)?/, "");
}

function sentence(s: string): string {
  const t = s.trim();
  return /[.!?]$/.test(t) ? t : `${t}.`;
}

function message(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

export function VideoImportScreen() {
  const { videoImport, jobs, menu, settings } = useAdapters();
  const weeks = useAsync(() => menu.listWeeks(), [menu]);
  // Demo mode has no AI to read a video (ticket #94): the screen says so and links to Choose your AI.
  const current = useAsync(() => settings.get(), [settings]);
  const demo = current.data?.agent === "demo";
  const history = useAsync(() => videoImport.list(), [videoImport]);
  const [url, setUrl] = useState("");
  const [week, setWeek] = useState<WeekId | null>(null);
  const [job, setJob] = useState<Job | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // videoImport.start's refusal ("Paste a link to a video."): a plain message, not an error state.
  const [refused, setRefused] = useState<string | null>(null);
  const [pollErrors, setPollErrors] = useState(0);
  // "Add to my Box": the core's last answer (picked, or full with the week's picks to swap from).
  const [boxed, setBoxed] = useState<AddToBox | null>(null);
  const [adding, setAdding] = useState(false);
  const alive = useRef(true);
  useEffect(
    () => () => {
      alive.current = false;
    },
    [],
  );

  const openWeeks = (weeks.data ?? []).filter((w: WeekSummary) => w.kind !== "past");
  const chosen = week ?? openWeeks.find((w) => w.kind === "current")?.id ?? openWeeks[0]?.id ?? null;

  // Poll the running import until it ends; a failed poll tries again a little later.
  useEffect(() => {
    if (!job || FINAL.has(job.status)) return;
    const t = setTimeout(
      () => {
        jobs.get(job.id).then(
          (next) => {
            if (!alive.current) return;
            setJob(next);
            setPollErrors(0);
            setError(null);
            if (FINAL.has(next.status)) history.reload();
          },
          (e: unknown) => {
            if (!alive.current) return;
            setError(`Can't see the import's progress: ${message(e)}`);
            setPollErrors((n) => n + 1);
          },
        );
      },
      Math.min(POLL_MS * 2 ** pollErrors, POLL_MAX_MS),
    );
    return () => clearTimeout(t);
  }, [job, jobs, pollErrors]);

  async function submit(e: FormEvent) {
    e.preventDefault();
    const link = url.trim();
    if (!link || !chosen) return;
    setBusy(true);
    setError(null);
    setRefused(null);
    try {
      const started = await videoImport.start(link, chosen);
      if (!alive.current) return;
      setJob(started);
      setBoxed(null);
      setUrl("");
      history.reload();
    } catch (err) {
      if (!alive.current) return;
      // A refused link or week is the person's to fix: show the message alone. Anything else is an error state.
      if (err instanceof CoreError && (err.code === "invalid" || err.code === "invalid_args")) setRefused(message(err));
      else setError(message(err));
    } finally {
      if (alive.current) setBusy(false);
    }
  }

  async function addToBox(recipeId: RecipeId, forWeek: WeekId, swapOut: RecipeId | null) {
    setAdding(true);
    setError(null);
    try {
      const answer = await videoImport.addToBox(recipeId, forWeek, swapOut);
      if (alive.current) setBoxed(answer);
    } catch (err) {
      if (alive.current) setError(`Couldn't add it to your Box: ${message(err)}`);
    } finally {
      if (alive.current) setAdding(false);
    }
  }

  const running = job !== null && !FINAL.has(job.status);
  const active = job ? activeRow(job.status) : -1;
  const done = job?.status === "done";
  const stateOf = (i: number): RowState => (done || i < active ? "done" : i === active ? "active" : "waiting");
  // The list was read when the import started: its row follows the live Job, like the panel above.
  const imported = history.data?.map((j) => (job && j.id === job.id ? job : j)) ?? null;

  return (
    <div className="video-import">
      <div>
        <h1>Import a recipe video</h1>
        <p className="muted">
          Paste a link to an Instagram Reel, a TikTok or a YouTube video. Your AI reads the caption, a recipe page it links to, the
          creator's comments and the video itself, and puts the recipe on your Menu. A video with no recipe in it stays out.
        </p>
      </div>

      {demo ? (
        <div className="notice notice--info" role="status">
          <Icon name="info" />
          <span className="notice__body">
            Video import needs a real AI to read the video, and Demo mode has none.{" "}
            <a href={href({ screen: "agent" })}>Choose an AI</a> to import recipe videos; your Plan and Pantry stay.
          </span>
        </div>
      ) : null}

      <form className="card video-import__form" onSubmit={submit}>
        <label className="field">
          <Icon name="link" size={18} />
          <span className="visually-hidden">Video link</span>
          <input
            type="url"
            inputMode="url"
            autoComplete="off"
            spellCheck={false}
            placeholder="https://www.instagram.com/reel/…"
            value={url}
            onChange={(e) => setUrl(e.target.value)}
            disabled={running || demo}
          />
        </label>
        <div className="video-import__row">
          <label className="video-import__week">
            <span className="text-14 muted">Add it to</span>
            <select value={chosen ?? ""} onChange={(e) => setWeek(e.target.value)} disabled={running || openWeeks.length === 0} aria-label="Week">
              {openWeeks.map((w) => (
                <option key={w.id} value={w.id}>
                  {w.kind === "current" ? `This week (${w.label})` : w.label}
                </option>
              ))}
            </select>
          </label>
          <button className="btn btn--primary" type="submit" disabled={busy || running || demo || !url.trim() || !chosen}>
            {busy ? <Spinner /> : null} Import
          </button>
        </div>
      </form>

      {refused ? (
        <div className="notice notice--danger" role="alert">
          <Icon name="alert" />
          <span className="notice__body">{sentence(refused)}</span>
        </div>
      ) : null}
      {error ? <ErrorState message={error} onRetry={pollErrors > 0 ? () => setPollErrors(0) : undefined} /> : null}

      {job ? (
        <section className="video-import__job" aria-labelledby="video-import-job">
          <h2 id="video-import-job" aria-live="polite">
            {done ? "Recipe added" : job.status === "no_recipe" ? "No recipe in this video" : job.status === "failed" ? "Couldn't import this video" : job.stepLabel}
          </h2>
          <p className="text-14 muted video-import__src">
            <Icon name="link" size={16} /> {shortLink(job.sourceUrl)}
          </p>

          {job.status === "no_recipe" ? (
            <div className="notice notice--info" role="status">
              <Icon name="info" />
              <span>
                {sentence(job.error ?? "Your AI found no dish being cooked.")} Try a video where someone cooks, with the ingredients said,
                written or shown.
              </span>
            </div>
          ) : job.status === "failed" ? (
            <div className="notice notice--danger" role="alert">
              <Icon name="alert" />
              <span>
                {sentence(job.error ?? "The download or the reading failed.")} Check that the post is public. Instagram sometimes
                needs you signed in: turn on your browser's cookies in <a href={href({ screen: "settings" })}>Settings</a>.
              </span>
            </div>
          ) : (
            <ol className="card video-import__steps" aria-label="Progress">
              {ROWS.map((r, i) => {
                const s = stateOf(i);
                return (
                  <li key={r.status} className="video-import__step" data-state={s} aria-current={s === "active" ? "step" : undefined}>
                    <span className="video-import__step-icon">
                      <Icon name={r.icon} size={20} />
                    </span>
                    <span className="video-import__step-text">
                      {s === "active" ? job.stepLabel : r.label}
                      <small>{r.hint}</small>
                    </span>
                    <span className="video-import__step-state">
                      {s === "done" ? <Icon name="check" size={20} title="Done" /> : s === "active" ? <Spinner label="In progress" /> : null}
                    </span>
                  </li>
                );
              })}
            </ol>
          )}

          {done && job.recipeId ? <ImportWarnings id={job.recipeId} /> : null}
          {done && job.recipeId ? (
            <div className="notice notice--ok">
              <Icon name="check" />
              <span className="notice__body">
                <span role="status">{boxed?.outcome === "picked" ? "It's in your Box." : sentence(job.stepLabel)}</span>
                <span className="notice__actions video-import__actions">
                  {boxed?.outcome === "picked" ? (
                    <a className="btn btn--primary" href={href({ screen: "box", week: boxed.menu.week })}>
                      See your box
                    </a>
                  ) : job.week ? (
                    <button
                      className="btn btn--primary"
                      type="button"
                      disabled={adding || boxed?.outcome === "full"}
                      onClick={() => void addToBox(job.recipeId!, job.week!, null)}
                    >
                      {adding && !boxed ? <Spinner /> : null} Add to my Box
                    </button>
                  ) : null}
                  <a className="btn btn--secondary" href={href({ screen: "menu", week: job.week ?? undefined })}>
                    See the Menu
                  </a>
                  <a className="btn btn--ghost" href={href({ screen: "recipe", id: job.recipeId, week: job.week ?? undefined })}>
                    Open the recipe
                  </a>
                </span>
              </span>
            </div>
          ) : null}

          {done && job.recipeId && boxed?.outcome === "full" ? (
            <SwapChoice answer={boxed} busy={adding} onSwap={(out) => void addToBox(job.recipeId!, boxed.menu.week, out)} onKeep={() => setBoxed(null)} />
          ) : null}
        </section>
      ) : null}

      <section aria-labelledby="video-import-history">
        <h2 id="video-import-history">Imported videos</h2>
        {history.error ? <ErrorState message={history.error} onRetry={history.reload} /> : null}
        {imported && imported.length === 0 ? <p className="muted">Nothing imported yet.</p> : null}
        {imported && imported.length > 0 ? (
          <ul className="video-import__history" aria-label="Imported videos">
            {imported.map((j) => (
              <li key={j.id} className="settings-row">
                <span className="settings-row__value">
                  <strong>{shortLink(j.sourceUrl)}</strong>
                  <span className="text-14 muted">{j.status === "done" ? j.stepLabel : j.status === "no_recipe" || j.status === "failed" ? (j.error ?? j.stepLabel) : j.stepLabel}</span>
                </span>
                {j.status === "done" && j.recipeId ? (
                  <a className="btn btn--secondary" href={href({ screen: "recipe", id: j.recipeId, week: j.week ?? undefined })}>
                    Open
                  </a>
                ) : (
                  <span className={`badge${j.status === "failed" ? " badge--danger" : ""}`}>{STATUS_WORD[j.status] ?? j.status}</span>
                )}
              </li>
            ))}
          </ul>
        ) : null}
      </section>
    </div>
  );
}

/** What the imported Recipe contains that the person avoids. If that can't be read it says so: silence would mean there
 *  is nothing. */
function ImportWarnings({ id }: { id: RecipeId }) {
  const { recipe } = useAdapters();
  const saved = useAsync(() => recipe.get(id), [recipe, id]);
  if (saved.error) return <ErrorState message={`Couldn't check this recipe for food you avoid: ${saved.error}`} onRetry={saved.reload} />;
  return <RecipeWarnings warnings={saved.data?.warnings} />;
}

/** A full Box for the week: say so and offer to swap one picked recipe out, as the Menu's Plan size does. */
function SwapChoice({ answer, busy, onSwap, onKeep }: { answer: AddToBox; busy: boolean; onSwap: (out: RecipeId) => void; onKeep: () => void }) {
  const { menu } = answer;
  const picked = menu.picks.map((id) => menu.cards.find((c) => c.id === id)).filter((c) => c !== undefined);
  return (
    <section className="card video-import__swap" aria-labelledby="video-import-swap">
      <h3 id="video-import-swap">Your Box is full</h3>
      <p className="muted">
        Your plan has {menu.pickLimit} recipes a week and this week's Box already holds them. Swap one out to make room; it stays on the
        Menu.
      </p>
      <ul className="video-import__swap-list" aria-label="Recipes in your Box">
        {picked.map((card) => (
          <li key={card.id} className="settings-row">
            <span className="settings-row__value">
              <strong>{card.title}</strong>
            </span>
            <button className="btn btn--secondary" type="button" disabled={busy} onClick={() => onSwap(card.id)} aria-label={`Swap out ${card.title}`}>
              Swap out
            </button>
          </li>
        ))}
      </ul>
      <button className="btn btn--ghost" type="button" disabled={busy} onClick={onKeep}>
        Keep my Box as it is
      </button>
    </section>
  );
}

const STATUS_WORD: Partial<Record<JobStatus, string>> = {
  queued: "Waiting",
  downloading: "Fetching",
  reading: "Picking frames",
  writing: "Writing",
  no_recipe: "No recipe",
  failed: "Failed",
  cancelled: "Cancelled",
};
