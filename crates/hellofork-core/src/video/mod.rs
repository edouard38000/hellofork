//! Video import (ticket #12): a Reel, TikTok or YouTube link becomes a Recipe on a week's Menu.
//!
//! One `video_import` Job per link, queued → downloading → reading → writing → done | no_recipe | failed:
//!
//! 1. downloading: yt-dlp fetches the video, its caption, and (best effort) its subtitles and the creator's own
//!    comments ([`ytdlp`]). Browser cookies only when the person turned on Settings' `cookieBrowser`.
//! 2. reading: ffmpeg picks up to 8 keyframes at the scene cuts, the opening and the last shot ([`ffmpeg`]).
//! 3. writing: the person's Agent reads the caption, a recipe page the caption links to, the creator's comments,
//!    then the subtitles and frames (`prompts/video_import.v1.txt`, frames passed as files) and answers one
//!    [`VideoReading`]: a [`RecipeDraft`], or `no_recipe` with the reason. A video without a recipe ends the Job
//!    as `no_recipe`; nothing is ever invented.
//! 4. The Recipe is saved, its card goes on the week's Menu (labelled "From a video"), and the frame the Agent
//!    picked as the finished dish becomes the card's photo (`photos/<recipe id>.jpg`, source `video_frame`).
//!
//! The downloaded video and frames live in `<data_dir>/videos/<job id>/` while the Job runs and are deleted when
//! it ends. A restart fails a Job it cut off ([`crate::jobs`]).

pub mod ffmpeg;
pub mod page;
pub(crate) mod run;
pub mod tools;
pub mod ytdlp;

use std::path::{Path, PathBuf};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::agent::AgentRunner;
use crate::agent::prompts::{JSON_RETRY, VIDEO_IMPORT};
use crate::api::CoreConfig;
use crate::error::{CoreError, ErrorCode, Result};
use crate::menu::{add_card_locked, recipe_id, start_lock};
use crate::recipes::check_draft;
use crate::store::{CardSource, Store, now};
use crate::types::*;
use crate::weeks;

pub use ffmpeg::{Extraction, Ffmpeg, Keyframe};
pub use ytdlp::{Fetched, YtDlp};

/// The folder under `data_dir` that holds each running import's download and frames.
pub const WORK_DIR: &str = "videos";
/// The pill on an imported card.
pub const CARD_LABEL: &str = "From a video";
/// How many imports `videoImport.list` returns.
pub const LIST_LIMIT: u32 = 50;
/// The one tool the Agent may use: Read, on the frames folder only (Claude Code only; the other CLIs get no tool
/// list). No web tool: the core fetches the linked recipe page itself ([`page`]), so a prompt-injected caption or
/// page has no way to fetch or send anything.
pub fn agent_tools(frames_dir: &Path) -> Vec<String> {
    // Claude Code's permission rules take an absolute path as `//abs/path/**`.
    vec![format!("Read(/{}/**)", frames_dir.display())]
}
/// With neither a caption nor subtitles, the frames are the only signal: add evenly spread ones too.
const MAX_FRAMES_SCREEN_ONLY: usize = 16;

/// How the video was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// The video makes a dish and `recipe` holds it.
    Recipe,
    /// No recipe in this video (see `reason`).
    NoRecipe,
}

/// Where most of the recipe came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FoundIn {
    Caption,
    Link,
    Comments,
    Video,
}

/// What the Agent answers for one video (validated against this type's JSON Schema).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct VideoReading {
    pub outcome: Outcome,
    /// Why there is no recipe (`no_recipe`); a short plain sentence.
    pub reason: Option<String>,
    pub found_in: Option<FoundIn>,
    /// The recipe, when `outcome` is `recipe`.
    pub recipe: Option<RecipeDraft>,
    /// The file name of the frame that best shows the finished dish ("kf_07.jpg"), or null.
    pub dish_frame: Option<String>,
}

/// Everything an import needs, besides the store.
#[derive(Debug, Clone)]
pub struct Importer {
    pub runner: AgentRunner,
    pub config: CoreConfig,
}

/// `videoImport.start`: checks the link, the week and the Agent, saves a queued Job and runs it in the background.
pub async fn start(store: &Store, importer: Importer, url: &str, week: &str) -> Result<Job> {
    let (job, agent) = prepare(store, url, week).await?;
    let started = job.clone();
    let store = store.clone();
    tokio::spawn(async move {
        run(&store, &importer, job, agent).await;
    });
    Ok(started)
}

/// Runs a whole import now and returns the final Job (tests, `hellofork-dev`).
pub async fn import_now(store: &Store, importer: &Importer, url: &str, week: &str) -> Result<Job> {
    let (job, agent) = prepare(store, url, week).await?;
    Ok(run(store, importer, job, agent).await)
}

/// `videoImport.list`: the newest imports first.
pub async fn list(store: &Store) -> Result<Vec<Job>> {
    store.jobs_of_kind(JobKind::VideoImport, LIST_LIMIT).await
}

async fn prepare(store: &Store, url: &str, week: &str) -> Result<(Job, AgentKind)> {
    let url = url.trim();
    if !ytdlp::is_link(url) {
        return Err(CoreError::new(
            ErrorCode::Invalid,
            "Paste a link to a Reel, TikTok or YouTube video (https://...).",
        ));
    }
    let week = weeks::parse(week)?;
    if weeks::kind(&week, weeks::today())? == WeekKind::Past {
        return Err(CoreError::new(
            ErrorCode::Invalid,
            "A past week's Menu can't change: import onto this week or a coming one.",
        ));
    }
    let agent = store.settings().await?.agent.ok_or_else(|| {
        CoreError::new(
            ErrorCode::Invalid,
            "Pick your AI in Settings first: it reads the video.",
        )
    })?;
    let at = now();
    let job = Job {
        id: format!("j_video_{}", unique()),
        kind: JobKind::VideoImport,
        status: JobStatus::Queued,
        step_label: "Waiting to start".into(),
        progress: None,
        week: Some(week),
        recipe_id: None,
        order_id: None,
        source_url: Some(url.to_string()),
        question: None,
        error: None,
        created_at: at.clone(),
        updated_at: at,
    };
    store.save_job(&job).await?;
    Ok((job, agent))
}

/// Runs one import to its end and returns the final Job (done, no_recipe or failed).
async fn run(store: &Store, importer: &Importer, mut job: Job, agent: AgentKind) -> Job {
    let work = importer.config.data_dir.join(WORK_DIR).join(&job.id);
    let result = steps(store, importer, &mut job, agent, &work).await;
    let _ = tokio::fs::remove_dir_all(&work).await;
    match result {
        Ok(Ended::Done { title, recipe_id }) => {
            job.status = JobStatus::Done;
            job.step_label = format!("{title} is on your Menu");
            job.recipe_id = Some(recipe_id);
        }
        Ok(Ended::NoRecipe(reason)) => {
            job.status = JobStatus::NoRecipe;
            job.step_label = "No recipe in this video".into();
            job.error = Some(reason);
        }
        Err(e) => {
            job.status = JobStatus::Failed;
            job.step_label = "Couldn't import this video".into();
            job.error = Some(e.message);
        }
    }
    job.progress = None;
    job.updated_at = now();
    let _ = store.save_job(&job).await;
    job
}

enum Ended {
    Done { title: String, recipe_id: RecipeId },
    NoRecipe(String),
}

async fn steps(
    store: &Store,
    importer: &Importer,
    job: &mut Job,
    agent: AgentKind,
    work: &Path,
) -> Result<Ended> {
    let url = job.source_url.clone().unwrap_or_default();
    let week = job.week.clone().unwrap_or_default();

    // 1. Download.
    step(store, job, JobStatus::Downloading, STEP_LABELS[0], 1).await;
    let yt_dlp = tools::yt_dlp(&importer.config)?;
    let ffmpeg = tools::ffmpeg(&importer.config).await?;
    let cookies = store.settings().await?.cookie_browser;
    let fetched = YtDlp {
        bin: yt_dlp,
        ffmpeg: Some(ffmpeg.clone()),
        cookies,
    }
    .fetch(&url, &work.join("media"))
    .await?;
    let linked = page::fetch_linked_page(fetched.caption.as_deref()).await;

    // 2. Keyframes.
    let has_text = |s: &Option<String>| s.as_deref().is_some_and(|t| !t.trim().is_empty());
    step(store, job, JobStatus::Reading, STEP_LABELS[1], 2).await;
    let ff = Ffmpeg::new(&ffmpeg);
    let frames_dir = work.join("frames");
    let extraction = ff.keyframes_into(&fetched.path, &frames_dir).await?;
    let mut frames: Vec<PathBuf> = extraction
        .keyframes
        .iter()
        .map(|k| k.path.clone())
        .collect();
    if extraction.selection == "scene"
        && !has_text(&fetched.caption)
        && !has_text(&fetched.subtitles)
    {
        let extra = ff
            .uniform_keyframes_into(&fetched.path, &frames_dir)
            .await?;
        frames.extend(extra.into_iter().map(|k| k.path));
        frames.truncate(MAX_FRAMES_SCREEN_ONLY);
    }

    // 3. The Agent reads it.
    step(store, job, JobStatus::Writing, STEP_LABELS[2], 3).await;
    let prompt = prompt_for(&url, &fetched, linked.as_ref(), &frames);
    let tools = agent_tools(&frames_dir);
    let tools: Vec<&str> = tools.iter().map(String::as_str).collect();
    let reading = read_video(&importer.runner, agent, &prompt, &frames, &tools).await?;
    let mut draft = match reading.outcome {
        Outcome::NoRecipe => {
            let reason = reading
                .reason
                .map(|r| r.trim().to_string())
                .filter(|r| !r.is_empty())
                .unwrap_or_else(|| "Your AI found no recipe in this video.".into());
            return Ok(Ended::NoRecipe(reason));
        }
        Outcome::Recipe => reading.recipe.ok_or_else(|| {
            CoreError::new(ErrorCode::AgentFailed, "Your AI answered without a recipe")
        })?,
    };

    // 4. Save the Recipe, its card and the dish frame.
    let id = recipe_id(&draft.title);
    let frame = dish_frame(reading.dish_frame.as_deref(), &frames);
    let photo = match frame {
        Some(f) => Some(
            save_frame(
                &importer.config.data_dir,
                &id,
                f,
                &url,
                (extraction.frame_width, extraction.frame_height),
            )
            .await?,
        ),
        None => None,
    };
    let origin = Origin::VideoImport {
        agent,
        source_url: url.clone(),
    };
    let card = card_for(&id, &draft, photo.clone(), origin.clone());
    // The card is built from the draft, so this only tidies (ids, step numbers); `read_video` already checked it.
    let _ = check_draft(&mut draft, &card, None);
    let title = draft.title.clone();
    let recipe = Recipe {
        id: id.clone(),
        draft,
        photo,
        origin,
        created_at: now(),
    };
    store.save_recipe(&recipe).await?;
    add_to_menu(store, &week, &card).await?;
    Ok(Ended::Done {
        title,
        recipe_id: id,
    })
}

/// Puts an imported card on `week`'s Menu by [`add_card_locked`]'s rule, holding the Menu writer's start lock so
/// "Write my Menu" can't start in between.
async fn add_to_menu(store: &Store, week: &str, card: &RecipeCard) -> Result<()> {
    let _lock = start_lock().lock().await;
    add_card_locked(store, week, card, CardSource::of(card)).await
}

/// The Job's `stepLabel` at each step (download, keyframes, Agent), in the words the Video import screen's rows
/// use: step 2 only picks frames; the Agent reads the caption, comments and frames in step 3.
pub const STEP_LABELS: [&str; 3] = [
    "Fetching the video",
    "Picking the key frames",
    "Writing the recipe",
];

/// Saves the Job at a new step (3 steps: download, keyframes, Agent).
async fn step(store: &Store, job: &mut Job, status: JobStatus, label: &str, done: u32) {
    job.status = status;
    job.step_label = label.to_string();
    job.progress = Some(Progress {
        done: done - 1,
        total: 3,
    });
    job.updated_at = now();
    let _ = store.save_job(job).await;
}

/// The prompt for one video.
pub fn prompt_for(
    url: &str,
    fetched: &Fetched,
    linked: Option<&page::LinkedPage>,
    frames: &[PathBuf],
) -> String {
    let or_none = |s: Option<&str>| {
        s.map(str::trim)
            .filter(|t| !t.is_empty())
            .unwrap_or("(none)")
            .to_string()
    };
    let comments = if fetched.creator_comments.is_empty() {
        "(none)".to_string()
    } else {
        fetched
            .creator_comments
            .iter()
            .map(|c| format!("- {}", c.trim()))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let names: Vec<String> = frames
        .iter()
        .filter_map(|f| f.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    VIDEO_IMPORT.render(&[
        ("url", url),
        ("title", &or_none(fetched.title.as_deref())),
        ("uploader", &or_none(fetched.uploader.as_deref())),
        ("caption", &or_none(fetched.caption.as_deref())),
        ("subtitles", &or_none(fetched.subtitles.as_deref())),
        ("creator_comments", &comments),
        (
            "linked_page_url",
            linked.map(|p| p.url.as_str()).unwrap_or("(none)"),
        ),
        (
            "linked_page",
            linked.map(|p| p.text.as_str()).unwrap_or("(none)"),
        ),
        (
            "frame_names",
            &if names.is_empty() {
                "none".to_string()
            } else {
                names.join(", ")
            },
        ),
    ])
}

/// Asks the Agent to read the video: schema-checked by the runner, then [`check_reading`]; an answer that fails
/// the check gets one more run with the problem named.
async fn read_video(
    runner: &AgentRunner,
    agent: AgentKind,
    prompt: &str,
    frames: &[PathBuf],
    tools: &[&str],
) -> Result<VideoReading> {
    let (mut reading, out) = runner
        .run_json::<VideoReading>(agent, prompt, frames, tools)
        .await?;
    let problem = match check_reading(&mut reading) {
        Ok(()) => return Ok(reading),
        Err(p) => p,
    };
    let retry = format!(
        "{prompt}\n\n{}",
        JSON_RETRY.render(&[("error", &problem), ("previous", out.text.trim())])
    );
    let (mut reading, _) = runner
        .run_json::<VideoReading>(agent, &retry, frames, tools)
        .await?;
    check_reading(&mut reading).map_err(|p| {
        CoreError::new(
            ErrorCode::AgentFailed,
            format!("The recipe your AI read still had a problem after one retry: {p}"),
        )
    })?;
    Ok(reading)
}

/// What the schema can't say: a `recipe` answer carries a recipe that passes the Recipe checks (amounts, ids,
/// steps); a `no_recipe` answer carries none.
pub fn check_reading(reading: &mut VideoReading) -> std::result::Result<(), String> {
    match reading.outcome {
        Outcome::NoRecipe => {
            reading.recipe = None;
            Ok(())
        }
        Outcome::Recipe => {
            let Some(draft) = reading.recipe.as_mut() else {
                return Err("outcome is \"recipe\" but `recipe` is null".into());
            };
            draft.title = draft.title.trim().to_string();
            if draft.title.is_empty() {
                return Err("the recipe has no title".into());
            }
            let card = card_for(
                "check",
                draft,
                None,
                Origin::Agent {
                    agent: AgentKind::Claude,
                },
            );
            check_draft(draft, &card, None)
        }
    }
}

/// The Menu card for an imported Recipe.
pub fn card_for(id: &str, draft: &RecipeDraft, photo: Option<Photo>, origin: Origin) -> RecipeCard {
    RecipeCard {
        id: id.to_string(),
        title: draft.title.clone(),
        subtitle: draft.subtitle.clone(),
        total_minutes: draft.total_minutes,
        calories: crate::recipes::card_calories(&draft.nutrition).unwrap_or(0),
        difficulty: draft.difficulty,
        tags: draft.tags.clone(),
        preferences: draft.preferences.clone(),
        main_protein: draft.main_protein.trim().to_lowercase(),
        label: Some(CARD_LABEL.into()),
        photo,
        photo_query: if draft.photo_query.trim().is_empty() {
            draft.title.clone()
        } else {
            draft.photo_query.clone()
        },
        recipe_status: RecipeStatus::Ready,
        origin,
        cooked: false,
    }
}

/// The frame the Agent named (by file name), else the last one (usually the finished dish).
pub fn dish_frame<'a>(named: Option<&str>, frames: &'a [PathBuf]) -> Option<&'a Path> {
    let named = named.map(|n| {
        Path::new(n.trim())
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default()
    });
    named
        .and_then(|n| {
            frames
                .iter()
                .find(|f| f.file_name().is_some_and(|x| x.to_string_lossy() == n))
        })
        .or_else(|| {
            // The scene keyframes (`kf_NN`), not the evenly spread extras, end on the last shot.
            frames
                .iter()
                .rfind(|f| {
                    f.file_name()
                        .is_some_and(|x| !x.to_string_lossy().starts_with("kf_uniform"))
                })
                .or(frames.last())
        })
        .map(PathBuf::as_path)
}

/// Copies the dish frame to `<data_dir>/photos/<recipe id>.jpg` and describes it as the card's photo.
async fn save_frame(
    data_dir: &Path,
    recipe_id: &str,
    frame: &Path,
    url: &str,
    (width, height): (u32, u32),
) -> Result<Photo> {
    let rel = format!("photos/{recipe_id}.jpg");
    let dest = data_dir.join(&rel);
    if let Some(dir) = dest.parent() {
        tokio::fs::create_dir_all(dir)
            .await
            .map_err(|e| CoreError::internal(format!("photos folder: {e}")))?;
    }
    tokio::fs::copy(frame, &dest)
        .await
        .map_err(|e| CoreError::internal(format!("dish frame: {e}")))?;
    Ok(Photo {
        url: None,
        file: Some(rel),
        width: Some(width),
        height: Some(height),
        source: PhotoSource::VideoFrame,
        credit: "Frame from the video".into(),
        credit_url: None,
        source_url: Some(url.to_string()),
        license: None,
    })
}

/// A unique-enough id suffix: the clock plus a process counter.
fn unique() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{:x}{:x}", nanos, N.fetch_add(1, Ordering::Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_named_frame_wins_else_the_last_scene_frame() {
        let frames: Vec<PathBuf> = ["kf_00.jpg", "kf_01.jpg", "kf_uniform_00.jpg"]
            .iter()
            .map(|n| PathBuf::from("/w/frames").join(n))
            .collect();
        assert_eq!(
            dish_frame(Some("kf_00.jpg"), &frames),
            Some(Path::new("/w/frames/kf_00.jpg"))
        );
        assert_eq!(
            dish_frame(Some("frames/kf_00.jpg"), &frames),
            Some(Path::new("/w/frames/kf_00.jpg"))
        );
        assert_eq!(
            dish_frame(Some("kf_99.jpg"), &frames),
            Some(Path::new("/w/frames/kf_01.jpg"))
        );
        assert_eq!(dish_frame(None, &[]), None);
    }

    #[test]
    fn a_recipe_answer_needs_a_recipe() {
        let mut r = VideoReading {
            outcome: Outcome::Recipe,
            reason: None,
            found_in: None,
            recipe: None,
            dish_frame: None,
        };
        assert!(check_reading(&mut r).is_err());
        r.outcome = Outcome::NoRecipe;
        assert!(check_reading(&mut r).is_ok());
    }

    /// An imported card for the first fixture Recipe.
    fn imported_card() -> RecipeCard {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/data/fixtures/recipes.json");
        let recipes: Vec<Recipe> =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let r = &recipes[0];
        card_for(
            &r.id,
            &r.draft,
            r.photo.clone(),
            Origin::VideoImport {
                agent: AgentKind::Claude,
                source_url: "https://example.com/v".into(),
            },
        )
    }

    /// A Menu whose write failed before any card has no cards, like an empty one: an imported card alone makes it
    /// `ready`, not `writing` with no job.
    #[tokio::test]
    async fn import_onto_a_failed_menu_with_no_cards_makes_it_ready() {
        let store = Store::in_memory().await.unwrap();
        store
            .set_menu_status("2026-W50", MenuStatus::Failed, Some("j_old"))
            .await
            .unwrap();

        add_to_menu(&store, "2026-W50", &imported_card())
            .await
            .unwrap();

        let menu = store.menu("2026-W50").await.unwrap();
        assert_eq!(menu.cards.len(), 1);
        assert_eq!(menu.status, MenuStatus::Ready);
        assert_eq!(menu.job_id, None);
    }

    /// The import waits for the Menu writer's start lock before it reads the Menu, so its card can't land between
    /// a rewrite's checks and its start, and can't mark a Menu that is being written `ready`.
    #[tokio::test]
    async fn import_waits_for_the_menu_writers_start_lock() {
        let store = Store::in_memory().await.unwrap();
        let card = imported_card();

        let held = start_lock().lock().await;
        let task = {
            let store = store.clone();
            tokio::spawn(async move { add_to_menu(&store, "2026-W50", &card).await })
        };
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        assert!(
            !task.is_finished(),
            "the import ran while the lock was held"
        );
        assert!(store.cards("2026-W50").await.unwrap().is_empty());
        // What "Write my Menu" does under the lock. An import that had read the Menu before the lock would still
        // think it empty and mark it `ready` with no job.
        store.start_menu("2026-W50", Some("j_w")).await.unwrap();

        drop(held);
        tokio::time::timeout(std::time::Duration::from_secs(5), task)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let menu = store.menu("2026-W50").await.unwrap();
        assert_eq!(menu.cards.len(), 1);
        assert_eq!(menu.status, MenuStatus::Writing);
        assert_eq!(menu.job_id.as_deref(), Some("j_w"));
    }
}
