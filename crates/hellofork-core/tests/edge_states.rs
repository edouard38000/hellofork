//! Edge states end to end (ticket #63, the parity list): each state HelloFork can be left in walks through the core
//! API (`Core::call`) on a temp data folder with a fake Agent CLI, so a regression fails one test named after its
//! state. Covered: an empty Menu (no Plan, then a Plan), the Agent not installed, the Agent failing mid-run, no Store
//! at a ZIP code, an Order with a pick still unwritten, and a restart in the middle of a job.
//!
//! The fake Agent CLI is the one of `tests/agent_runner.rs` (a shell script named `claude`; for its n-th run it
//! prints `out.<n>`, writes `err.<n>` to stderr, exits with `exit.<n>`, and saves its prompt and pid), with one
//! change: instead of a fixed 30-second hang it waits while a `hold` file exists, so a test decides when a run
//! ends. Integration test files can't share code without a module another ticket owns, hence the copy.
//!
//! A Menu write that succeeds goes through `MenuWriter` with photos off instead of `menu.writeMenu`: the core's
//! writer looks photos up on Openverse, and these tests never reach the network. Writes that fail never get that
//! far, so they go through `menu.writeMenu`.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use hellofork_core::menu::MenuWriter;
use hellofork_core::types::*;
use hellofork_core::{Core, CoreConfig, CoreError, ErrorCode, Store, jobs, weeks};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

const SCRIPT_TEXT: &str = r#"#!/bin/sh
DIR="$(cd "$(dirname "$0")" && pwd)"
if [ "$1" = "--version" ]; then echo "1.0.0"; exit 0; fi
# Count runs (mkdir is atomic); give up if the test's folder is gone.
n=1
while ! mkdir "$DIR/run.$n" 2>/dev/null; do
  n=$((n+1))
  if [ $n -gt 200 ]; then exit 1; fi
done
echo $$ > "$DIR/pid.$n"
cat > "$DIR/prompt.$n"
while [ -f "$DIR/hold" ]; do sleep 0.05; done
if [ -f "$DIR/out.$n" ]; then cat "$DIR/out.$n"; fi
if [ -f "$DIR/err.$n" ]; then cat "$DIR/err.$n" >&2; fi
if [ -f "$DIR/exit.$n" ]; then exit "$(cat "$DIR/exit.$n")"; fi
exit 0
"#;

/// The script, written and closed once before any test spawns it (an executable written while another thread
/// forks can't be run until that child execs: "Text file busy" on Linux). Each test links to it.
fn shared_script() -> &'static Path {
    static SCRIPT: OnceLock<(tempfile::TempDir, PathBuf)> = OnceLock::new();
    &SCRIPT
        .get_or_init(|| {
            let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
            let path = dir.path().join("fake-agent");
            std::fs::write(&path, SCRIPT_TEXT).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            (dir, path)
        })
        .1
}

/// A fake `claude` in a folder of its own: the script keeps its state next to the link it ran through.
struct Fake {
    dir: tempfile::TempDir,
}

impl Fake {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(shared_script(), dir.path().join("claude")).unwrap();
        Self { dir }
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    /// A core on `data` that finds only this fake (plus the system folders `sh`, `cat` and `mkdir` live in).
    fn config(&self, data: &Path) -> CoreConfig {
        CoreConfig {
            agent_dirs: Some(vec![
                self.path().to_path_buf(),
                PathBuf::from("/usr/bin"),
                PathBuf::from("/bin"),
            ]),
            ..CoreConfig::new(data)
        }
    }

    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.path().join(name), text).unwrap();
    }

    fn remove(&self, name: &str) {
        std::fs::remove_file(self.path().join(name)).unwrap();
    }

    /// Claude Code's stream-json carrying `answer` for the n-th run.
    fn answer(&self, n: usize, answer: &str) {
        let out = format!(
            "{}\n{}\n",
            json!({"type": "system", "subtype": "init", "tools": ["Read"]}),
            json!({"type": "result", "subtype": "success", "is_error": false, "result": answer}),
        );
        self.write(&format!("out.{n}"), &out);
    }

    fn runs(&self) -> usize {
        (1..)
            .take_while(|n| self.path().join(format!("run.{n}")).exists())
            .count()
    }

    fn prompt(&self, n: usize) -> String {
        std::fs::read_to_string(self.path().join(format!("prompt.{n}"))).unwrap_or_default()
    }

    fn pid(&self, n: usize) -> Option<u32> {
        std::fs::read_to_string(self.path().join(format!("pid.{n}")))
            .ok()?
            .trim()
            .parse()
            .ok()
    }
}

/// Whether the process runs (a zombie, ended but not yet reaped, counts as gone).
fn alive(pid: u32) -> bool {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System};
    let pid = Pid::from_u32(pid);
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing(),
    );
    sys.process(pid)
        .is_some_and(|p| p.status() != ProcessStatus::Zombie)
}

/// Waits up to `limit` for `done` (blocking: for checks outside a runtime).
fn wait_until(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < limit {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    done()
}

async fn call<T: DeserializeOwned>(core: &Core, method: &str, args: Value) -> T {
    let value = core
        .call(method, args)
        .await
        .unwrap_or_else(|e| panic!("{method}: {e}"));
    serde_json::from_value(value).unwrap()
}

async fn call_err(core: &Core, method: &str, args: Value) -> CoreError {
    match core.call(method, args).await {
        Ok(v) => panic!("{method} should be refused, got {v}"),
        Err(e) => e,
    }
}

async fn get_menu(core: &Core, week: &str) -> Menu {
    call(core, "menu.getMenu", json!({ "week": week })).await
}

async fn get_job(core: &Core, id: &str) -> Job {
    call(core, "jobs.get", json!({ "id": id })).await
}

/// Polls `jobs.get` until the job is final, as the screens do.
async fn finish(core: &Core, id: &str) -> Job {
    let start = Instant::now();
    loop {
        let job = get_job(core, id).await;
        if matches!(
            job.status,
            JobStatus::Done | JobStatus::Failed | JobStatus::Cancelled | JobStatus::NoRecipe
        ) {
            return job;
        }
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "job {id} never finished"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn this_week() -> String {
    weeks::week_id(weeks::today())
}

fn plan() -> Plan {
    Plan {
        preferences: vec![Preference::MeatAndVeggies, Preference::QuickAndEasy],
        people: 2,
        recipes_per_week: 2,
        avoid_allergens: vec![Allergen::Peanuts],
        avoid_ingredients: vec!["mushrooms".into()],
        notes: String::new(),
        diet: None,
        tastes: Tastes::default(),
    }
}

/// The Agent chosen in onboarding.
async fn choose_claude(core: &Core) {
    let _: Settings = call(
        core,
        "settings.update",
        json!({ "patch": { "agent": "claude" } }),
    )
    .await;
}

async fn save_plan(core: &Core) {
    let _: Plan = call(core, "menu.savePlan", json!({ "plan": plan() })).await;
}

fn card(title: &str, protein: &str, minutes: u32) -> Value {
    json!({
        "title": title,
        "subtitle": "with Garlic Green Beans",
        "totalMinutes": minutes,
        "calories": 620,
        "difficulty": "easy",
        "tags": ["Quick"],
        "preferences": ["meat_and_veggies"],
        "mainProtein": protein,
        "photoQuery": format!("{} plate", title.to_lowercase()),
    })
}

fn three_cards() -> String {
    json!({"cards": [
        card("Honey Garlic Chicken", "chicken", 30),
        card("Black Bean Tacos", "black beans", 20),
        card("Turkey Chili", "turkey", 40),
    ]})
    .to_string()
}

/// The Menu writer `menu.writeMenu` uses, with photos off (no network).
async fn offline_writer(core: &Core) -> MenuWriter {
    MenuWriter {
        store: core.store().await.unwrap().clone(),
        runner: core.agent_runner(),
        agent: AgentKind::Claude,
        photos: None,
        pexels_key: None,
    }
}

fn fixture<T: DeserializeOwned>(name: &str) -> T {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../src/data/fixtures")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The fixture Menu's four cards on `week`, none of them with a full Recipe yet, the Menu ready.
async fn put_fixture_menu(store: &Store, week: &str) {
    let menu: Menu = fixture("menu.json");
    store.start_menu(week, None).await.unwrap();
    for c in menu.cards {
        let c = RecipeCard {
            recipe_status: RecipeStatus::Card,
            cooked: false,
            ..c
        };
        store.add_card(week, &c).await.unwrap();
    }
    store
        .set_menu_status(week, MenuStatus::Ready, None)
        .await
        .unwrap();
}

// ---------------------------------------------------------------- empty Menu

#[tokio::test]
async fn empty_menu_without_a_plan_then_written_once_the_plan_is_saved() {
    let fake = Fake::new();
    let data = tempfile::tempdir().unwrap();
    let core = Core::new(fake.config(data.path()));
    choose_claude(&core).await;
    // Each test writes its own week (next week here), so a failure names one Menu.
    let week = weeks::shift(&this_week(), 1).unwrap();

    // No Plan: the Menu is empty and can't be written.
    let menu = get_menu(&core, &week).await;
    assert_eq!(menu.status, MenuStatus::Empty);
    assert!(menu.cards.is_empty() && menu.picks.is_empty());
    assert_eq!(menu.error, None);
    let err = call_err(&core, "menu.writeMenu", json!({ "week": week })).await;
    assert_eq!(err.code, ErrorCode::Invalid);
    assert!(err.message.contains("Plan"), "{}", err.message);
    assert_eq!(fake.runs(), 0, "no Agent run without a Plan");

    // A Plan: still empty until written.
    save_plan(&core).await;
    assert_eq!(get_menu(&core, &week).await.status, MenuStatus::Empty);

    // Written: `writing` while the Agent works, then `ready` with its cards.
    fake.write("hold", "");
    fake.answer(1, &three_cards());
    let job = offline_writer(&core).await.start_menu(&week).await.unwrap();
    let writing = get_menu(&core, &week).await;
    assert_eq!(writing.status, MenuStatus::Writing);
    assert_eq!(writing.job_id.as_deref(), Some(job.id.as_str()));
    assert_eq!(get_job(&core, &job.id).await.status, JobStatus::Writing);
    fake.remove("hold");
    let done = finish(&core, &job.id).await;
    assert_eq!(done.status, JobStatus::Done, "{:?}", done.error);
    let ready = get_menu(&core, &week).await;
    assert_eq!(ready.status, MenuStatus::Ready);
    assert_eq!(ready.job_id, None);
    assert_eq!(ready.cards.len(), 3);
    assert_eq!(ready.error, None);
}

// ---------------------------------------------------------------- Agent failure

#[tokio::test]
async fn agent_not_installed_fails_the_menu_at_once_with_the_reason() {
    let data = tempfile::tempdir().unwrap();
    // No folder to find an Agent in: as on a computer without Claude Code.
    let config = CoreConfig {
        agent_dirs: Some(Vec::new()),
        ..CoreConfig::new(data.path())
    };
    let week = this_week();
    let reason = {
        let core = Core::new(config.clone());
        choose_claude(&core).await;
        save_plan(&core).await;
        let started = Instant::now();
        let job: Job = call(&core, "menu.writeMenu", json!({ "week": week })).await;
        let done = finish(&core, &job.id).await;
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "a missing Agent fails at once"
        );
        assert_eq!(done.status, JobStatus::Failed);
        let reason = done.error.unwrap();
        assert!(reason.contains("not installed"), "{reason}");
        let menu = get_menu(&core, &week).await;
        assert_eq!(menu.status, MenuStatus::Failed);
        assert_eq!(menu.error.as_deref(), Some(reason.as_str()));
        reason
    };

    // Reopened (a reload, or a restart): the Menu still says why.
    let core = Core::new(config);
    let menu = get_menu(&core, &week).await;
    assert_eq!(menu.status, MenuStatus::Failed);
    assert_eq!(menu.error.as_deref(), Some(reason.as_str()));
}

#[tokio::test]
async fn agent_error_mid_run_fails_the_menu_and_try_again_works() {
    let fake = Fake::new();
    let data = tempfile::tempdir().unwrap();
    let core = Core::new(fake.config(data.path()));
    choose_claude(&core).await;
    save_plan(&core).await;
    // Two weeks out: this test's own week.
    let week = weeks::shift(&this_week(), 2).unwrap();

    // The first run starts, then the Agent exits with an error and no answer.
    fake.write("err.1", "API Error: 529 overloaded\n");
    fake.write("exit.1", "1");
    let job: Job = call(&core, "menu.writeMenu", json!({ "week": week })).await;
    let failed = finish(&core, &job.id).await;
    assert_eq!(failed.status, JobStatus::Failed);
    let reason = failed.error.unwrap();
    assert!(reason.contains("529 overloaded"), "{reason}");
    let menu = get_menu(&core, &week).await;
    assert_eq!(menu.status, MenuStatus::Failed);
    assert_eq!(menu.error.as_deref(), Some(reason.as_str()));
    assert_eq!(fake.runs(), 1, "an Agent error isn't retried on its own");

    // Try again, now that the Agent answers.
    fake.answer(2, &three_cards());
    let again = offline_writer(&core).await.start_menu(&week).await.unwrap();
    assert_ne!(again.id, job.id);
    let done = finish(&core, &again.id).await;
    assert_eq!(done.status, JobStatus::Done, "{:?}", done.error);
    let menu = get_menu(&core, &week).await;
    assert_eq!(menu.status, MenuStatus::Ready);
    assert_eq!(menu.cards.len(), 3);
    assert_eq!(menu.error, None);
}

// ---------------------------------------------------------------- no Store found

#[tokio::test]
async fn no_store_at_the_zip_comes_back_empty_and_saves_nothing() {
    let fake = Fake::new();
    let data = tempfile::tempdir().unwrap();
    let core = Core::new(fake.config(data.path()));
    choose_claude(&core).await;
    // The only retailer the Agent finds there isn't a grocer.
    let answer = json!({"addressPostalCode": "99950", "stores": [
        {"name": "Corner Pharmacy", "slug": null, "logoUrl": null, "kind": "pharmacy"}
    ]});
    fake.answer(1, &answer.to_string());

    let listing: StoreListing = call(
        &core,
        "agent.listStores",
        json!({ "kind": "claude", "postalCode": "99950" }),
    )
    .await;
    assert!(listing.stores.is_empty());
    assert_eq!(fake.runs(), 1);
    let settings: Settings = call(&core, "settings.get", Value::Null).await;
    assert_eq!(settings.store, None, "no Store saved");
    assert_eq!(settings.postal_code, None, "no ZIP code saved");

    // A ZIP code that isn't one never reaches the Agent.
    let err = call_err(
        &core,
        "agent.listStores",
        json!({ "kind": "claude", "postalCode": "9995" }),
    )
    .await;
    assert_eq!(err.code, ErrorCode::Invalid);
    assert_eq!(fake.runs(), 1);
}

// ---------------------------------------------------------------- Order with an unwritten pick

#[tokio::test]
async fn order_with_an_unwritten_pick_is_refused_before_any_cart_call() {
    let fake = Fake::new();
    let data = tempfile::tempdir().unwrap();
    let core = Core::new(fake.config(data.path()));
    choose_claude(&core).await;
    save_plan(&core).await;
    let week = this_week();
    let store = core.store().await.unwrap();
    put_fixture_menu(store, &week).await;
    // One pick has its full Recipe, the other is still a card.
    let recipes: Vec<Recipe> = fixture("recipes.json");
    let chicken = recipes
        .iter()
        .find(|r| r.id == "r_honey_garlic_chicken")
        .unwrap();
    store.save_recipe(chicken).await.unwrap();
    let _: Menu = call(
        &core,
        "menu.setPicks",
        json!({ "week": week, "picks": ["r_honey_garlic_chicken", "r_steak_fajita_bowls"] }),
    )
    .await;

    let err = call_err(&core, "order.start", json!({ "week": week })).await;
    assert_eq!(err.code, ErrorCode::Invalid);
    assert_eq!(
        err.message,
        "1 picked recipe is still being written. Order once your Box has all of them."
    );
    assert_eq!(fake.runs(), 0, "no Agent run, so no cart call");
    assert!(
        store
            .jobs_of_kind(JobKind::Order, 10)
            .await
            .unwrap()
            .is_empty(),
        "no Order job"
    );
    let result: Option<OrderResult> = call(&core, "order.getResult", json!({ "week": week })).await;
    assert_eq!(result, None);
}

// ---------------------------------------------------------------- restart during a job

/// HelloFork closes mid-job: core A starts a Menu write and a Recipe write whose Agent runs hang, then is dropped
/// without any cleanup (its runtime is leaked mid-run, as after a crash). Core B opens the same folder: both jobs
/// are failed with the restart reason, A's Agent runs are gone, the Menu offers Try again, and the cut-off Recipe
/// write starts again.
#[test]
fn restart_during_a_job_fails_it_ends_its_run_and_queues_the_recipe_again() {
    let fake = Fake::new();
    fake.write("hold", "");
    let data = tempfile::tempdir().unwrap();
    let config = fake.config(data.path());
    let week = this_week();
    // Three weeks out: this test's own week.
    let next = weeks::shift(&week, 3).unwrap();

    let first = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let (recipe_job, menu_job, pids) = first.block_on(async {
        let core = Core::new(config.clone());
        choose_claude(&core).await;
        save_plan(&core).await;
        let store = core.store().await.unwrap().clone();
        put_fixture_menu(&store, &week).await;
        let _: Menu = call(
            &core,
            "menu.setPicks",
            json!({ "week": week, "picks": ["r_steak_fajita_bowls"] }),
        )
        .await;
        let recipe_job: Job = call(
            &core,
            "recipe.write",
            json!({ "id": "r_steak_fajita_bowls" }),
        )
        .await;
        let menu_job: Job = call(&core, "menu.writeMenu", json!({ "week": next })).await;
        // Both runs started and recorded.
        let start = Instant::now();
        loop {
            let recorded = jobs::agent_runs(&store).await.unwrap();
            let pids: Vec<u32> = (1..=2).filter_map(|n| fake.pid(n)).collect();
            if pids.len() == 2 && pids.iter().all(|p| recorded.contains(p)) {
                break (recipe_job, menu_job, pids);
            }
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "the runs never started"
            );
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    });
    std::mem::forget(first);
    assert!(pids.iter().all(|&p| alive(p)));
    assert!(
        fake.prompt(1).contains("Steak Fajita Bowls")
            || fake.prompt(2).contains("Steak Fajita Bowls")
    );

    let second = tokio::runtime::Runtime::new().unwrap();
    second.block_on(async {
        let core = Core::new(config);
        // Opening the store is HelloFork's start.
        core.store().await.unwrap();
        assert!(
            wait_until(Duration::from_secs(10), || pids.iter().all(|&p| !alive(p))),
            "an Agent run outlived the restart"
        );
        for id in [&recipe_job.id, &menu_job.id] {
            let job = get_job(&core, id).await;
            assert_eq!(job.status, JobStatus::Failed, "{id}");
            assert_eq!(
                job.error.as_deref(),
                Some(jobs::CLOSED_WHILE_RUNNING),
                "{id}"
            );
        }
        // The cut-off Menu waits for Try again, with the reason.
        let menu = get_menu(&core, &next).await;
        assert_eq!(menu.status, MenuStatus::Failed);
        assert_eq!(menu.error.as_deref(), Some(jobs::CLOSED_WHILE_RUNNING));

        // The cut-off Recipe is written again, picked card first.
        fake.remove("hold");
        let start = Instant::now();
        while fake.prompt(3).is_empty() {
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "the cut-off Recipe write never started again"
            );
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(
            fake.prompt(3).contains("Steak Fajita Bowls"),
            "{}",
            fake.prompt(3)
        );
        let store = core.store().await.unwrap();
        let rewrite = store
            .jobs_of_kind(JobKind::Recipe, 20)
            .await
            .unwrap()
            .into_iter()
            .find(|j| {
                j.id != recipe_job.id && j.recipe_id.as_deref() == Some("r_steak_fajita_bowls")
            })
            .expect("a new Recipe job for the cut-off card");
        // It runs to its end (the run answers nothing, so it fails at once) before the folders go.
        finish(&core, &rewrite.id).await;
    });
}
