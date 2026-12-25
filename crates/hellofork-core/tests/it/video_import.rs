//! Video import (ticket #12), offline: a video ffmpeg generates in the test, a fake yt-dlp that "downloads" it,
//! and a fake Agent CLI (the script of `tests/common/mod.rs`). Covers the keyframes (lifted from the earlier recipe-video project's
//! `media/tests/extract.rs`), a link that becomes a Recipe on the week's Menu with its picture, a video with no
//! recipe, a failed download, and browser cookies read only when the Setting is on. Skipped without ffmpeg.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use hellofork_core::agent::{AgentRunner, Finder};
use hellofork_core::types::*;
use hellofork_core::video::{self, Ffmpeg, Importer};
use hellofork_core::{Core, CoreConfig, ErrorCode, Store, weeks};
use serde_json::{Value, json};

use crate::common::{link_agent, script};

/// The installed ffmpeg. Tests that need it skip without it on a dev machine, but CI must have it: a silent skip
/// there would hide the whole pipeline.
fn ffmpeg() -> Option<PathBuf> {
    let found = Finder::from_env().find("ffmpeg");
    assert!(
        found.is_some() || std::env::var_os("CI").is_none(),
        "ffmpeg must be installed in CI for the video import tests"
    );
    found
}

/// 4 hard cuts over 10 s (testsrc, smptebars, red, blue, mandelbrot) at 160×120, plus a sine tone. Made once.
fn test_video() -> &'static Path {
    static VIDEO: OnceLock<(tempfile::TempDir, PathBuf)> = OnceLock::new();
    &VIDEO
        .get_or_init(|| {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("cuts.mp4");
            let status = Command::new(ffmpeg().unwrap())
                .args(["-hide_banner", "-loglevel", "error", "-y"])
                .args(["-f", "lavfi", "-i", "testsrc=size=160x120:rate=10:duration=2"])
                .args(["-f", "lavfi", "-i", "smptebars=size=160x120:rate=10:duration=2"])
                .args(["-f", "lavfi", "-i", "color=c=red:size=160x120:rate=10:duration=2"])
                .args(["-f", "lavfi", "-i", "color=c=blue:size=160x120:rate=10:duration=2"])
                .args(["-f", "lavfi", "-i", "mandelbrot=size=160x120:rate=10"])
                .args(["-f", "lavfi", "-i", "sine=frequency=440:duration=10"])
                .args([
                    "-filter_complex",
                    "[4]trim=duration=2,setpts=PTS-STARTPTS[m];[0][1][2][3][m]concat=n=5:v=1:a=0[v]",
                    "-map",
                    "[v]",
                    "-map",
                    "5",
                    "-pix_fmt",
                    "yuv420p",
                    "-shortest",
                ])
                .arg(&path)
                .status()
                .expect("run ffmpeg");
            assert!(status.success(), "could not generate the test video");
            (dir, path)
        })
        .1
}

// ---------------------------------------------------------------- keyframes

#[tokio::test]
async fn generated_video_gives_capped_keyframes_at_the_cuts() {
    let Some(bin) = ffmpeg() else {
        eprintln!("skipping: ffmpeg not installed");
        return;
    };
    let out = tempfile::tempdir().unwrap();
    let ex = Ffmpeg::new(bin)
        .keyframes_into(test_video(), out.path())
        .await
        .unwrap();
    // 1 opening frame + 4 cuts.
    assert_eq!(ex.selection, "scene");
    assert!(
        ex.keyframes.len() >= 3 && ex.keyframes.len() <= video::ffmpeg::MAX_KEYFRAMES,
        "{:?}",
        ex.keyframes
    );
    assert!((9.5..=10.5).contains(&ex.duration_s), "{}", ex.duration_s);
    // The long side goes to 1280, aspect kept.
    assert_eq!((ex.frame_width, ex.frame_height), (1280, 960));
    for (i, kf) in ex.keyframes.iter().enumerate() {
        assert_eq!(kf.index, i);
        let len = std::fs::metadata(&kf.path).unwrap().len();
        assert!(len > 0, "{} is {len} bytes", kf.path.display());
    }
    assert_eq!(ex.keyframe_times.len(), ex.keyframes.len());
    assert_eq!(ex.keyframe_times[0], 0.0);
}

/// The screen-only fallback: frames spread over the whole 10 s, ignoring the cuts.
#[tokio::test]
async fn uniform_keyframes_span_the_video() {
    let Some(bin) = ffmpeg() else {
        eprintln!("skipping: ffmpeg not installed");
        return;
    };
    let out = tempfile::tempdir().unwrap();
    let uniform = Ffmpeg::new(bin)
        .uniform_keyframes_into(test_video(), out.path())
        .await
        .unwrap();
    // About one frame every 2 s over 10 s.
    assert_eq!(uniform.len(), 5, "{uniform:?}");
    assert!(uniform.iter().all(|k| k.path.is_file()));
}

#[tokio::test]
async fn a_missing_video_is_not_found() {
    let Some(bin) = ffmpeg() else { return };
    let out = tempfile::tempdir().unwrap();
    let err = Ffmpeg::new(bin)
        .keyframes_into(Path::new("/no/such/video.mp4"), out.path())
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::NotFound);
}

// ---------------------------------------------------------------- the import

/// A fake yt-dlp: the download pass copies `video` into the `-P` folder with `info.json`, prints the file's path
/// and records its arguments in `ytdlp.<n>`; the extras pass (`--skip-download`) writes nothing. `fail` makes the
/// download fail like a private post.
const YT_DLP: &str = r#"#!/bin/sh
DIR="$(cd "$(dirname "$0")" && pwd)"
n=1
while ! mkdir "$DIR/yt.$n" 2>/dev/null; do n=$((n+1)); done
printf '%s\n' "$@" > "$DIR/ytdlp.$n"
P=""; SKIP=""
while [ $# -gt 0 ]; do
  case "$1" in
    -P) P="$2"; shift ;;
    --skip-download) SKIP=1 ;;
  esac
  shift
done
if [ -n "$SKIP" ]; then exit 0; fi
if [ -f "$DIR/fail" ]; then echo "ERROR: [Instagram] abc123: This content isn't available" >&2; exit 1; fi
mkdir -p "$P"
cp "$(cat "$DIR/video")" "$P/abc123.mp4"
cp "$DIR/info.json" "$P/abc123.info.json"
echo "$P/abc123.mp4"
"#;

struct Fakes {
    dir: tempfile::TempDir,
}

impl Fakes {
    fn new(info: Value) -> Self {
        let dir = tempfile::tempdir().unwrap();
        link_agent(dir.path(), "claude");
        script(&dir.path().join("yt-dlp"), YT_DLP);
        std::fs::write(dir.path().join("info.json"), info.to_string()).unwrap();
        std::fs::write(
            dir.path().join("video"),
            test_video().to_string_lossy().as_bytes(),
        )
        .unwrap();
        Self { dir }
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn importer(&self, data_dir: &Path) -> Importer {
        Importer {
            runner: AgentRunner::with_finder(Finder::with_dirs(vec![
                self.path().to_path_buf(),
                PathBuf::from("/usr/bin"),
                PathBuf::from("/bin"),
            ])),
            config: CoreConfig {
                data_dir: data_dir.to_path_buf(),
                yt_dlp: Some(self.path().join("yt-dlp")),
                ffmpeg: ffmpeg(),
                web_dist: None,
                agent_dirs: None,
            },
        }
    }

    fn answer(&self, n: Option<usize>, answer: &Value) {
        let name = n.map_or("out".to_string(), |n| format!("out.{n}"));
        std::fs::write(self.path().join(name), claude_out(&answer.to_string())).unwrap();
    }

    fn agent_runs(&self) -> usize {
        (1..)
            .take_while(|n| self.path().join(format!("run.{n}")).exists())
            .count()
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.path().join(name)).unwrap()
    }
}

/// Claude Code's stream-json for one answer.
fn claude_out(answer: &str) -> String {
    format!(
        "{}\n{}\n{}\n",
        json!({"type": "system", "subtype": "init", "tools": ["Read"]}),
        json!({"type": "assistant", "message": {"content": [{"type": "text", "text": answer}]}}),
        json!({"type": "result", "subtype": "success", "is_error": false, "result": answer}),
    )
}

fn info() -> Value {
    json!({
        "id": "abc123",
        "title": "Crispy chili garlic noodles",
        "uploader": "noodlecreator",
        "description": "Crispy chili garlic noodles 🌶️\n\n8 oz dried wheat noodles\n4 cloves garlic, minced\n2 tbsp chili crisp\n2 tbsp soy sauce\n1 tbsp rice vinegar\n2 scallions, sliced",
    })
}

/// The recipe the fake Agent reads from the caption above.
fn noodles() -> Value {
    json!({
        "title": "Crispy Chili Garlic Noodles",
        "subtitle": "with Scallions",
        "description": "Chewy wheat noodles tossed in garlicky chili crisp and soy. Ready in fifteen minutes.",
        "totalMinutes": 15,
        "prepMinutes": 5,
        "difficulty": "easy",
        "tags": ["Quick", "Spicy"],
        "preferences": ["veggie", "quick_and_easy"],
        "mainProtein": "veggie",
        "allergens": ["wheat", "soy"],
        "utensils": ["Large pot", "Large bowl"],
        "baseServings": 2,
        "ingredients": [
            {"id": "i1", "name": "Dried wheat noodles", "amount": 8, "unit": "oz", "pantry": false, "note": null},
            {"id": "i2", "name": "Garlic", "amount": 4, "unit": "clove", "pantry": false, "note": "minced"},
            {"id": "i3", "name": "Chili crisp", "amount": 2, "unit": "tbsp", "pantry": false, "note": null},
            {"id": "i4", "name": "Soy sauce", "amount": 2, "unit": "tbsp", "pantry": false, "note": null},
            {"id": "i5", "name": "Rice vinegar", "amount": 1, "unit": "tbsp", "pantry": false, "note": null},
            {"id": "i6", "name": "Scallions", "amount": 2, "unit": "count", "pantry": false, "note": "sliced"}
        ],
        "nutrition": {
            "energyKcal": 520.4, "fatG": 14, "saturatedFatG": 2, "carbohydrateG": 82, "sugarG": 4,
            "dietaryFiberG": 4, "proteinG": 15, "cholesterolMg": 0, "sodiumMg": 1400
        },
        "steps": [
            {"index": 1, "text": "Cook the dried wheat noodles in a large pot of boiling water until tender. Drain.", "ingredientIds": ["i1"], "timerMinutes": 8},
            {"index": 2, "text": "In a large bowl, stir the garlic, chili crisp, soy sauce and rice vinegar together.", "ingredientIds": ["i2", "i3", "i4", "i5", "i9"], "timerMinutes": null},
            {"index": 3, "text": "Toss the noodles in the sauce and top with the scallions.", "ingredientIds": ["i1", "i6"], "timerMinutes": null}
        ]
    })
}

fn reading() -> Value {
    json!({
        "outcome": "recipe",
        "reason": null,
        "foundIn": "caption",
        "recipe": noodles(),
    })
}

const URL: &str = "https://www.instagram.com/reel/abc123/";

fn this_week() -> WeekId {
    weeks::week_id(weeks::today())
}

async fn store_with_agent(cookies: Option<CookieBrowser>) -> Store {
    let store = Store::in_memory().await.unwrap();
    store
        .update_settings(SettingsPatch {
            agent: Some(Some(AgentKind::Claude)),
            cookie_browser: Some(cookies),
            ..Default::default()
        })
        .await
        .unwrap();
    store
}

/// The Job's step labels are the Video import screen's row titles (`ROWS` in
/// `src/screens/VideoImport/VideoImportScreen.tsx`): change both together. Step 2 only picks frames.
#[test]
fn step_labels_match_the_screens_rows() {
    assert_eq!(
        video::STEP_LABELS,
        [
            "Fetching the video",
            "Picking the key frames",
            "Writing the recipe"
        ]
    );
}

#[tokio::test]
async fn a_reel_becomes_a_recipe_on_this_weeks_menu_with_its_picture() {
    if ffmpeg().is_none() {
        eprintln!("skipping: ffmpeg not installed");
        return;
    }
    let fakes = Fakes::new(info());
    fakes.answer(None, &reading());
    let data = tempfile::tempdir().unwrap();
    let store = store_with_agent(None).await;
    let week = this_week();

    let job = video::import_now(&store, &fakes.importer(data.path()), URL, &week)
        .await
        .unwrap();
    assert_eq!(job.status, JobStatus::Done, "{job:?}");
    assert_eq!(job.kind, JobKind::VideoImport);
    assert_eq!(
        job.step_label,
        "Crispy Chili Garlic Noodles is on your Menu"
    );
    assert_eq!(job.source_url.as_deref(), Some(URL));
    assert_eq!(job.week.as_deref(), Some(week.as_str()));
    let id = job.recipe_id.clone().unwrap();
    assert!(id.starts_with("r_crispy_chili_garlic_noodles_"), "{id}");

    // The Recipe: the Agent's draft, tidied (unknown ingredient ref dropped), with the video as its origin.
    let recipe = store.recipe(&id).await.unwrap().unwrap();
    assert_eq!(recipe.draft.title, "Crispy Chili Garlic Noodles");
    assert_eq!(
        recipe.draft.steps[1].ingredient_ids,
        ["i2", "i3", "i4", "i5"]
    );
    assert_eq!(
        recipe.origin,
        Origin::VideoImport {
            agent: AgentKind::Claude,
            source_url: URL.into()
        }
    );

    // Ticket #108: the import landed in the Cookbook.
    let kept = store.cookbook_status(&id).await.unwrap();
    assert_eq!(kept.source, Some(CookbookSource::Imported));
    assert_eq!(
        hellofork_core::cookbook::list(&store).await.unwrap()[0]
            .card
            .id,
        id
    );

    // The card on this week's Menu, ready, labelled, with the picture drawn from the Recipe.
    let menu = store.menu(&week).await.unwrap();
    assert_eq!(menu.status, MenuStatus::Ready);
    assert_eq!(menu.cards.len(), 1);
    let card = &menu.cards[0];
    assert_eq!(card.id, id);
    assert_eq!(card.label, Some(CardLabel::FromVideo));
    assert_eq!(card.recipe_status, RecipeStatus::Ready);
    assert_eq!(card.calories, 520);
    assert_eq!(card.picture, recipe.picture);
    assert!(
        card.picture.icons.contains(&"noodles".to_string()),
        "{:?}",
        card.picture
    );
    // No frame is saved as a photo any more.
    assert!(!data.path().join("photos").exists());

    // The Agent got the caption, the frames as files, and Read on the frames folder only: no web tool.
    let prompt = fakes.read("prompt.1");
    assert!(prompt.contains("8 oz dried wheat noodles"), "{prompt}");
    assert!(prompt.contains("kf_00.jpg"), "{prompt}");
    let args = fakes.read("args.1");
    assert!(args.contains("--add-dir"), "{args}");
    assert!(args.contains("--tools\nRead\n"), "{args}");
    let frames = data.path().join("videos").join(&job.id).join("frames");
    assert!(
        args.contains(&format!("--allowedTools\nRead(/{}/**)\n", frames.display())),
        "{args}"
    );
    assert!(!args.contains("WebFetch"), "{args}");

    // The download folder is gone; the list shows the import.
    assert!(!data.path().join("videos").join(&job.id).exists());
    let list = video::list(&store).await.unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0], job);
}

/// The person chose the video: food they avoid never stops its import and never changes its Recipe. The Recipe says
/// what it contains.
#[tokio::test]
async fn an_import_with_food_the_person_avoids_is_kept_and_says_so() {
    if ffmpeg().is_none() {
        return;
    }
    let fakes = Fakes::new(info());
    fakes.answer(None, &reading());
    let data = tempfile::tempdir().unwrap();
    let importer = fakes.importer(data.path());
    let core = Core::new(importer.config.clone());
    let store = core.store().await.unwrap();
    store
        .update_settings(SettingsPatch {
            agent: Some(Some(AgentKind::Claude)),
            ..Default::default()
        })
        .await
        .unwrap();
    let mut plan: Plan =
        serde_json::from_str(include_str!("../../../../src/data/fixtures/plan.json")).unwrap();
    plan.avoid_allergens = vec![Allergen::Milk, Allergen::Soy];
    plan.avoid_ingredients = vec!["scallion".into(), "pork".into()];
    store.save_plan(&plan).await.unwrap();

    let job = video::import_now(store, &importer, URL, &this_week())
        .await
        .unwrap();
    assert_eq!(job.status, JobStatus::Done, "{job:?}");
    // The Agent was asked once: what the person avoids is no reason to ask again for another recipe.
    assert_eq!(fakes.agent_runs(), 1);
    let id = job.recipe_id.unwrap();
    assert_eq!(store.menu(&this_week()).await.unwrap().cards[0].id, id);

    let says = json!(["Contains soy and scallions, which you avoid."]);
    let recipe = core.call("recipe.get", json!({ "id": id })).await.unwrap();
    assert_eq!(recipe["warnings"], says);
    let names = |r: &Value| {
        let all = r["ingredients"].as_array().unwrap().iter();
        all.map(|i| i["name"].clone()).collect::<Vec<_>>()
    };
    assert_eq!(names(&recipe), names(&noodles()));
    let for_four = json!({ "id": id, "people": 4 });
    let scaled = core.call("recipe.scale", for_four).await.unwrap();
    assert_eq!(scaled["warnings"], says);
}

#[tokio::test]
async fn a_video_without_a_recipe_ends_as_no_recipe_and_adds_nothing() {
    if ffmpeg().is_none() {
        return;
    }
    let fakes = Fakes::new(
        json!({"id": "abc123", "title": "Our trip to Rome", "description": "Best pasta place in Rome!"}),
    );
    fakes.answer(
        None,
        &json!({
            "outcome": "no_recipe",
            "reason": "A restaurant review: nothing is cooked in the video.",
            "foundIn": null, "recipe": null,
        }),
    );
    let data = tempfile::tempdir().unwrap();
    let store = store_with_agent(None).await;
    let week = this_week();

    let job = video::import_now(&store, &fakes.importer(data.path()), URL, &week)
        .await
        .unwrap();
    assert_eq!(job.status, JobStatus::NoRecipe, "{job:?}");
    assert_eq!(
        job.error.as_deref(),
        Some("A restaurant review: nothing is cooked in the video.")
    );
    assert_eq!(job.recipe_id, None);
    assert_eq!(store.menu(&week).await.unwrap().status, MenuStatus::Empty);
    assert!(store.recipes().await.unwrap().is_empty());
}

#[tokio::test]
async fn an_answer_without_a_recipe_is_retried_once() {
    if ffmpeg().is_none() {
        return;
    }
    let fakes = Fakes::new(info());
    fakes.answer(
        Some(1),
        &json!({"outcome": "recipe", "reason": null, "foundIn": "caption", "recipe": null}),
    );
    fakes.answer(Some(2), &reading());
    let data = tempfile::tempdir().unwrap();
    let store = store_with_agent(None).await;

    let job = video::import_now(&store, &fakes.importer(data.path()), URL, &this_week())
        .await
        .unwrap();
    assert_eq!(job.status, JobStatus::Done, "{job:?}");
    assert_eq!(fakes.agent_runs(), 2);
    assert!(fakes.read("prompt.2").contains("`recipe` is null"));
    let card = &store.menu(&this_week()).await.unwrap().cards[0];
    assert!(!card.picture.icons.is_empty());
}

#[tokio::test]
async fn an_agent_that_never_answers_json_fails_the_job_and_adds_nothing() {
    if ffmpeg().is_none() {
        return;
    }
    let fakes = Fakes::new(info());
    std::fs::write(
        fakes.path().join("out"),
        claude_out("Sorry, I can't read this video."),
    )
    .unwrap();
    let data = tempfile::tempdir().unwrap();
    let store = store_with_agent(None).await;

    let job = video::import_now(&store, &fakes.importer(data.path()), URL, &this_week())
        .await
        .unwrap();
    assert_eq!(job.status, JobStatus::Failed, "{job:?}");
    assert_eq!(job.step_label, "Couldn't import this video");
    assert!(job.error.is_some());
    // The bad answer got its one retry, then the import stopped: no Recipe, the Menu untouched, no files left.
    assert_eq!(fakes.agent_runs(), 2);
    assert!(store.recipes().await.unwrap().is_empty());
    assert_eq!(
        store.menu(&this_week()).await.unwrap().status,
        MenuStatus::Empty
    );
    assert!(!data.path().join("videos").join(&job.id).exists());
}

#[tokio::test]
async fn a_failed_download_fails_the_job_without_asking_the_agent() {
    if ffmpeg().is_none() {
        return;
    }
    let fakes = Fakes::new(info());
    std::fs::write(fakes.path().join("fail"), "").unwrap();
    let data = tempfile::tempdir().unwrap();
    let store = store_with_agent(None).await;

    let job = video::import_now(&store, &fakes.importer(data.path()), URL, &this_week())
        .await
        .unwrap();
    assert_eq!(job.status, JobStatus::Failed);
    assert_eq!(job.step_label, "Couldn't import this video");
    let error = job.error.unwrap();
    assert!(error.starts_with("yt-dlp: exited with"), "{error}");
    assert!(error.contains("This content isn't available"), "{error}");
    assert_eq!(fakes.agent_runs(), 0);
    // A failed import is saved and listed too.
    assert_eq!(
        store.job(&job.id).await.unwrap().unwrap().status,
        JobStatus::Failed
    );
}

#[tokio::test]
async fn browser_cookies_are_read_only_when_the_setting_is_on() {
    if ffmpeg().is_none() {
        return;
    }
    for (setting, expected) in [
        (None, None),
        (Some(CookieBrowser::Firefox), Some("firefox")),
    ] {
        let fakes = Fakes::new(info());
        fakes.answer(None, &reading());
        let data = tempfile::tempdir().unwrap();
        let store = store_with_agent(setting).await;
        let job = video::import_now(&store, &fakes.importer(data.path()), URL, &this_week())
            .await
            .unwrap();
        assert_eq!(job.status, JobStatus::Done, "{job:?}");
        let args = fakes.read("ytdlp.1");
        match expected {
            None => assert!(!args.contains("--cookies-from-browser"), "{args}"),
            Some(b) => assert!(
                args.contains(&format!("--cookies-from-browser\n{b}\n")),
                "{args}"
            ),
        }
    }
}

#[tokio::test]
async fn start_checks_the_link_the_week_and_the_agent() {
    let data = tempfile::tempdir().unwrap();
    let core = Core::new(CoreConfig::new(data.path()));
    let week = this_week();

    let err = core
        .start_video_import("not a link".into(), week.clone())
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::Invalid);

    let past = weeks::shift(&week, -2).unwrap();
    let err = core.start_video_import(URL.into(), past).await.unwrap_err();
    assert_eq!(err.code, ErrorCode::Invalid);
    assert!(err.message.contains("past week"), "{}", err.message);

    // No Agent picked yet.
    let err = core.start_video_import(URL.into(), week).await.unwrap_err();
    assert_eq!(err.code, ErrorCode::Invalid);
    assert!(err.message.contains("Pick your AI"), "{}", err.message);
    assert!(core.list_video_imports().await.unwrap().is_empty());
}
