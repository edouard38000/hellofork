//! The Agent runner against the fake Agent CLI of `tests/common/mod.rs` (named `claude`, `codex` or `gemini` in a
//! temp folder the runner searches instead of PATH). Covers: good JSON, bad JSON then the retry, bad twice, not
//! signed in, not installed, the Instacart reach check and the Store list, and ticket #54's checks that a run never
//! outlives HelloFork (killed, or restarted on the same data).
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use hellofork_core::agent::{AgentRunner, Finder, RunRequest, bundled_claude_dirs, schema_of};
use hellofork_core::types::{AgentKind, InstacartReach, Job, JobKind, JobStatus, StoreSource};
use hellofork_core::{Core, CoreConfig, ErrorCode, jobs};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::common::{alive, link_agent, wait_until};

struct Fake {
    dir: tempfile::TempDir,
}

impl Fake {
    /// A folder of its own with a fake `binary` in it: a symlink to the shared script, which keeps its state
    /// next to the link it was run through (`$0`), so tests don't share runs.
    fn new(binary: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        link_agent(dir.path(), binary);
        Self { dir }
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn runner(&self) -> AgentRunner {
        // The fake's folder, plus the system folders `sh`, `cat` and `mkdir` live in.
        AgentRunner::with_finder(Finder::with_dirs(vec![
            self.path().to_path_buf(),
            PathBuf::from("/usr/bin"),
            PathBuf::from("/bin"),
        ]))
    }

    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.path().join(name), text).unwrap();
    }

    fn runs(&self) -> usize {
        (1..)
            .take_while(|n| self.path().join(format!("run.{n}")).exists())
            .count()
    }

    fn prompt(&self, n: usize) -> String {
        std::fs::read_to_string(self.path().join(format!("prompt.{n}"))).unwrap()
    }

    fn args(&self) -> String {
        std::fs::read_to_string(self.path().join("args")).unwrap_or_default()
    }

    /// The pid of the n-th run, once it has started.
    fn pid(&self, n: usize) -> Option<u32> {
        std::fs::read_to_string(self.path().join(format!("pid.{n}")))
            .ok()?
            .trim()
            .parse()
            .ok()
    }
}

/// Claude Code's stream-json for one answer, after an init event listing `tools`.
fn claude_out(tools: &[&str], answer: &str) -> String {
    format!(
        "{}\n{}\n{}\n",
        json!({"type": "system", "subtype": "init", "tools": tools}),
        json!({"type": "assistant", "message": {"content": [{"type": "text", "text": answer}]}}),
        json!({"type": "result", "subtype": "success", "is_error": false, "result": answer}),
    )
}

const INSTACART: &[&str] = &[
    "Read",
    "mcp__claude_ai_Instacart__cart",
    "mcp__claude_ai_Instacart__retailers",
    "mcp__claude_ai_Instacart__search_products",
];

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Dish {
    title: String,
    total_minutes: u32,
}

#[tokio::test]
async fn good_json_comes_back_validated() {
    let fake = Fake::new("claude");
    fake.write(
        "out",
        &claude_out(
            INSTACART,
            "Here it is:\n```json\n{\"title\":\"Tacos\",\"totalMinutes\":25}\n```",
        ),
    );
    let (dish, out) = fake
        .runner()
        .run_json::<Dish>(AgentKind::Claude, "Write a dish.", &[], &[])
        .await
        .unwrap();
    assert_eq!(
        dish,
        Dish {
            title: "Tacos".into(),
            total_minutes: 25
        }
    );
    assert_eq!(out.attempts, 1);
    assert_eq!(out.tools.len(), 4);
    let prompt = fake.prompt(1);
    assert!(prompt.starts_with("Write a dish."));
    assert!(prompt.contains("JSON Schema"));
    assert!(prompt.contains("totalMinutes"));
    assert!(fake.args().contains("stream-json"));
}

#[tokio::test]
async fn bad_json_gets_one_retry_with_the_error() {
    let fake = Fake::new("claude");
    fake.write("out.1", &claude_out(&[], "{\"title\":\"Tacos\"}"));
    fake.write(
        "out.2",
        &claude_out(&[], "{\"title\":\"Tacos\",\"totalMinutes\":25}"),
    );
    let (dish, out) = fake
        .runner()
        .run_json::<Dish>(AgentKind::Claude, "Write a dish.", &[], &[])
        .await
        .unwrap();
    assert_eq!(dish.total_minutes, 25);
    assert_eq!(out.attempts, 2);
    assert_eq!(fake.runs(), 2);
    let retry = fake.prompt(2);
    assert!(retry.contains("could not be used"), "{retry}");
    assert!(retry.contains("totalMinutes"), "the error names the field");
    assert!(
        retry.contains("{\"title\":\"Tacos\"}"),
        "the previous answer"
    );
}

#[tokio::test]
async fn bad_json_twice_fails() {
    let fake = Fake::new("claude");
    fake.write("out", &claude_out(&[], "Sorry, I can't write JSON today."));
    let err = fake
        .runner()
        .run_json::<Dish>(AgentKind::Claude, "Write a dish.", &[], &[])
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::AgentFailed);
    assert!(err.message.contains("after one retry"), "{}", err.message);
    assert_eq!(fake.runs(), 2, "exactly one retry");
}

#[tokio::test]
async fn run_without_schema_returns_text() {
    let fake = Fake::new("claude");
    fake.write("out", &claude_out(&[], "ok"));
    let out = fake
        .runner()
        .run(AgentKind::Claude, RunRequest::new("Say ok"))
        .await
        .unwrap();
    assert_eq!(out.value, Value::String("ok".into()));
}

#[tokio::test]
async fn not_signed_in() {
    let fake = Fake::new("claude");
    fake.write(
        "out",
        &format!(
            "{}\n",
            json!({"type": "result", "subtype": "success", "is_error": true, "result": "Not logged in · Please run /login"})
        ),
    );
    fake.write("exit.1", "1");
    fake.write("exit.2", "1");
    let runner = fake.runner();
    let status = runner.status(AgentKind::Claude).await;
    assert!(status.installed);
    assert_eq!(status.signed_in, Some(false));
    let err = runner
        .run_json::<Dish>(AgentKind::Claude, "Write a dish.", &[], &[])
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::AgentNotSignedIn);
    let err = runner.check_instacart(AgentKind::Claude).await.unwrap_err();
    assert_eq!(err.code, ErrorCode::AgentNotSignedIn);
}

#[tokio::test]
async fn signed_in_with_version() {
    let fake = Fake::new("claude");
    fake.write("version", "2.4.0 (Claude Code)\n");
    fake.write("out", &claude_out(INSTACART, "ok"));
    let status = fake.runner().status(AgentKind::Claude).await;
    assert!(status.installed);
    assert_eq!(status.version.as_deref(), Some("2.4.0"));
    assert_eq!(status.signed_in, Some(true));
    assert_eq!(status.label, "Claude Code");
    assert!(status.path.unwrap().ends_with("/claude"));
}

/// The Claude desktop app's `claude-code` folder in a temp folder: the macOS layout
/// (`<version>/<build>/claude.app/Contents/MacOS/claude`) for 2.1.331, the Windows one (`<version>/claude`) for
/// 2.1.99, each a fake Agent answering "ok". Returns the folder and the newest version's binary folder.
fn desktop_app_claude() -> (tempfile::TempDir, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let newest = root
        .path()
        .join("2.1.331/5cdc5c10ac5c/claude.app/Contents/MacOS");
    let older = root.path().join("2.1.99");
    for (dir, version) in [
        (&newest, "2.1.331 (Claude Code)"),
        (&older, "2.1.99 (Claude Code)"),
    ] {
        std::fs::create_dir_all(dir).unwrap();
        link_agent(dir, "claude");
        std::fs::write(dir.join("version"), format!("{version}\n")).unwrap();
        std::fs::write(dir.join("out"), claude_out(INSTACART, "ok")).unwrap();
    }
    // The desktop app's mark of a complete download.
    std::fs::write(root.path().join("2.1.331/5cdc5c10ac5c/.verified"), "").unwrap();
    (root, newest)
}

fn runner_with(dirs: Vec<PathBuf>) -> AgentRunner {
    let mut dirs = dirs;
    dirs.extend([PathBuf::from("/usr/bin"), PathBuf::from("/bin")]);
    AgentRunner::with_finder(Finder::with_dirs(dirs))
}

#[tokio::test]
async fn desktop_app_claude_code_is_found_and_signed_in_newest_first() {
    let (root, newest) = desktop_app_claude();
    let empty_path = tempfile::tempdir().unwrap();
    let mut dirs = vec![empty_path.path().to_path_buf()];
    dirs.extend(bundled_claude_dirs(root.path()));
    let status = runner_with(dirs).status(AgentKind::Claude).await;
    assert!(status.installed);
    assert_eq!(
        status.path.as_deref(),
        Some(newest.join("claude").to_str().unwrap())
    );
    assert_eq!(status.version.as_deref(), Some("2.1.331"));
    assert_eq!(status.signed_in, Some(true));
    // The sign-in check ran the newest bundled copy, never the older one.
    assert!(newest.join("run.1").exists());
    assert!(!root.path().join("2.1.99/run.1").exists());
}

#[tokio::test]
async fn a_path_install_wins_over_the_desktop_app() {
    let (root, newest) = desktop_app_claude();
    let path_install = Fake::new("claude");
    path_install.write("version", "2.4.0 (Claude Code)\n");
    path_install.write("out", &claude_out(INSTACART, "ok"));
    let mut dirs = vec![path_install.path().to_path_buf()];
    dirs.extend(bundled_claude_dirs(root.path()));
    let status = runner_with(dirs).status(AgentKind::Claude).await;
    assert_eq!(
        status.path.as_deref(),
        Some(path_install.path().join("claude").to_str().unwrap())
    );
    assert_eq!(status.version.as_deref(), Some("2.4.0"));
    assert_eq!(path_install.runs(), 1);
    assert!(!newest.join("run.1").exists());
}

#[tokio::test]
async fn not_installed() {
    let empty = tempfile::tempdir().unwrap();
    let runner = AgentRunner::with_finder(Finder::with_dirs(vec![empty.path().to_path_buf()]));
    for kind in [AgentKind::Claude, AgentKind::Codex, AgentKind::Gemini] {
        let status = runner.status(kind).await;
        assert!(!status.installed);
        assert_eq!(status.signed_in, None);
        assert!(status.install_url.starts_with("https://"));
        let err = runner.run(kind, RunRequest::new("hi")).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::AgentNotInstalled);
    }
}

#[tokio::test]
async fn claude_reach_from_the_init_event() {
    let fake = Fake::new("claude");
    fake.write("out", &claude_out(INSTACART, "ok"));
    let r = fake
        .runner()
        .check_instacart(AgentKind::Claude)
        .await
        .unwrap();
    assert_eq!(r.reach, InstacartReach::FullCartFill);
    assert!(r.setup.is_none());

    let fake = Fake::new("claude");
    fake.write("out", &claude_out(&["Read", "Bash"], "ok"));
    let r = fake
        .runner()
        .check_instacart(AgentKind::Claude)
        .await
        .unwrap();
    assert_eq!(r.reach, InstacartReach::ListOnly);
    assert!(r.setup.unwrap().url.contains("claude.ai"));
}

/// Claude Code's stream-json like [`claude_out`], with the claude.ai Instacart connector in `status`.
fn claude_out_with_connector(tools: &[&str], status: &str) -> String {
    format!(
        "{}\n{}\n{}\n",
        json!({"type": "system", "subtype": "init", "tools": tools,
               "mcp_servers": [{"name": "claude.ai Instacart", "status": status}]}),
        json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "ok"}]}}),
        json!({"type": "result", "subtype": "success", "is_error": false, "result": "ok"}),
    )
}

#[tokio::test]
async fn claude_reach_looks_again_when_the_connector_is_still_pending() {
    // Cold start: the first init event lists the connector as pending with no tools, the second has them.
    let fake = Fake::new("claude");
    fake.write("out.1", &claude_out_with_connector(&["Read"], "pending"));
    fake.write("out.2", &claude_out_with_connector(INSTACART, "connected"));
    let r = fake
        .runner()
        .check_instacart(AgentKind::Claude)
        .await
        .unwrap();
    assert_eq!(r.reach, InstacartReach::FullCartFill);
    assert_eq!(fake.runs(), 2);

    // Still pending: list only, after exactly one more look.
    let fake = Fake::new("claude");
    fake.write("out", &claude_out_with_connector(&["Read"], "pending"));
    let r = fake
        .runner()
        .check_instacart(AgentKind::Claude)
        .await
        .unwrap();
    assert_eq!(r.reach, InstacartReach::ListOnly);
    assert!(r.detail.contains("pending"), "{}", r.detail);
    assert_eq!(fake.runs(), 2);

    // A second look that fails keeps the first answer.
    let fake = Fake::new("claude");
    fake.write("out.1", &claude_out_with_connector(&["Read"], "pending"));
    fake.write("exit.2", "1");
    let r = fake
        .runner()
        .check_instacart(AgentKind::Claude)
        .await
        .unwrap();
    assert_eq!(r.reach, InstacartReach::ListOnly);
    assert_eq!(fake.runs(), 2);

    // Connected, or not there at all: one look is enough.
    for out in [
        claude_out_with_connector(INSTACART, "connected"),
        claude_out_with_connector(&["Read"], "needs-auth"),
        claude_out(&["Read"], "ok"),
    ] {
        let fake = Fake::new("claude");
        fake.write("out", &out);
        fake.runner()
            .check_instacart(AgentKind::Claude)
            .await
            .unwrap();
        assert_eq!(fake.runs(), 1);
    }
}

#[tokio::test]
async fn claude_lists_stores_with_read_only_instacart_tools() {
    let fake = Fake::new("claude");
    // What the claude.ai Instacart retailers tool gives today: names only, so most slugs are derived.
    let answer = json!({"addressPostalCode": "94110", "stores": [
        {"name": "Safeway", "slug": "safeway", "logoUrl": "https://example.com/safeway.png", "kind": "grocery"},
        {"name": "Sprouts Farmers Market", "slug": null, "logoUrl": "http://example.com/sprouts.png", "kind": "grocery"},
        {"name": "Smart & Final", "slug": "Smart & Final", "logoUrl": "data:image/png;base64,AAAA", "kind": "grocery"},
        {"name": "Costco", "slug": null, "logoUrl": null, "kind": "wholesale_club"},
        {"name": "Safeway", "slug": null, "logoUrl": null, "kind": "grocery"}
    ]});
    fake.write("out", &claude_out(INSTACART, &answer.to_string()));
    let listing = fake
        .runner()
        .list_stores(AgentKind::Claude, "94110")
        .await
        .unwrap();
    assert_eq!(listing.address_postal_code.as_deref(), Some("94110"));
    let stores = listing.stores;
    let ids: Vec<&str> = stores.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["safeway", "sprouts", "smart-final", "costco"]);
    assert_eq!(stores[0].name, "Safeway");
    assert_eq!(stores[2].name, "Smart & Final");
    assert_eq!(stores[1].source, StoreSource::Instacart);
    // Ticket #140: only an HTTPS logo is kept, the one kind the window's CSP `img-src` loads from outside.
    assert_eq!(
        stores[0].logo_url.as_deref(),
        Some("https://example.com/safeway.png")
    );
    assert_eq!(stores[1].logo_url, None);
    assert_eq!(stores[2].logo_url, None);
    // Every id makes a Store search link on Instacart, not the all-Instacart fallback.
    for s in &stores {
        assert_eq!(
            hellofork_core::order::search_url(Some(s), "garlic"),
            format!("https://www.instacart.com/store/{}/s?k=garlic", s.id)
        );
    }
    assert!(fake.prompt(1).contains("94110"));
    assert!(fake.prompt(1).contains("Never make a slug up"));
    let args = fake.args();
    let after = |flag: &str| {
        let rest = &args[args
            .find(flag)
            .unwrap_or_else(|| panic!("{flag} in {args}"))
            + flag.len()..];
        rest.split_whitespace().next().unwrap_or("").to_string()
    };
    assert_eq!(
        after("--allowedTools"),
        "mcp__claude_ai_Instacart__retailers"
    );
    assert!(
        after("--disallowedTools").contains("mcp__claude_ai_Instacart__cart"),
        "the Store list never gets the cart tool"
    );

    let err = fake
        .runner()
        .list_stores(AgentKind::Claude, "nope")
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::Invalid);
}

#[tokio::test]
async fn store_list_keeps_grocers_only() {
    let fake = Fake::new("codex");
    let answer = json!({"addressPostalCode": null, "stores": [
        {"name": "Kroger", "slug": "kroger", "logoUrl": null, "kind": "grocery"},
        {"name": "CVS®", "slug": null, "logoUrl": null, "kind": "pharmacy"},
        {"name": "Walgreens", "slug": "walgreens", "logoUrl": null, "kind": "grocery"},
        {"name": "Total Wine & More", "slug": null, "logoUrl": null, "kind": "alcohol"},
        {"name": "Petco", "slug": "petco", "logoUrl": null, "kind": "pet"},
        {"name": "Costco", "slug": "costco", "logoUrl": null, "kind": "Wholesale club"},
        {"name": "Corner Shop", "slug": null, "logoUrl": null, "kind": "convenience"}
    ]});
    fake.write("last.1", &answer.to_string());
    fake.write("out", "{\"type\":\"turn.completed\"}\n");
    let stores = fake
        .runner()
        .list_stores(AgentKind::Codex, " 10001 ")
        .await
        .unwrap()
        .stores;
    let ids: Vec<&str> = stores.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(
        ids,
        ["kroger", "costco"],
        "a drugstore labelled grocery is still dropped"
    );
    let prompt = fake.prompt(1);
    assert!(prompt.contains("ZIP code 10001"), "{prompt}");
    assert!(prompt.contains("Only grocery retailers"), "{prompt}");
    assert!(
        prompt.contains("never pass set_default_address_id"),
        "the Store list never changes the person's address"
    );
}

#[tokio::test]
async fn store_list_says_which_address_zip_its_stores_deliver_to() {
    let safeway = json!({"name": "Safeway", "slug": null, "logoUrl": null, "kind": "grocery"});
    let list = |zip: Value, typed: &'static str| {
        let answer = json!({"addressPostalCode": zip, "stores": [safeway.clone()]});
        async move {
            let fake = Fake::new("claude");
            fake.write("out", &claude_out(INSTACART, &answer.to_string()));
            fake.runner()
                .list_stores(AgentKind::Claude, typed)
                .await
                .unwrap()
        }
    };
    // The address is in the typed ZIP code (reported as ZIP+4).
    let l = list(json!("94110-2201"), "94110").await;
    assert_eq!(l.address_postal_code.as_deref(), Some("94110"));
    assert_eq!(l.stores.len(), 1);
    // The address is in another ZIP code: the stores stay, and the screen says where they deliver.
    let l = list(json!("CA 94110"), "10001").await;
    assert_eq!(l.address_postal_code.as_deref(), Some("94110"));
    assert_eq!(
        l.stores.len(),
        1,
        "an unconfirmed ZIP never empties the list"
    );
    // The tool's result didn't show the address.
    let l = list(Value::Null, "10001").await;
    assert_eq!(l.address_postal_code, None);
    assert_eq!(l.stores.len(), 1);
    // Something that isn't a ZIP code counts as unknown.
    let l = list(json!("nowhere"), "10001").await;
    assert_eq!(l.address_postal_code, None);
}

#[tokio::test]
async fn store_list_is_empty_only_when_no_grocer_is_listed() {
    let fake = Fake::new("claude");
    let answer = json!({"addressPostalCode": "99950", "stores": [
        {"name": "CVS®", "slug": null, "logoUrl": null, "kind": "pharmacy"}
    ]});
    fake.write("out", &claude_out(INSTACART, &answer.to_string()));
    let l = fake
        .runner()
        .list_stores(AgentKind::Claude, "99950")
        .await
        .unwrap();
    assert!(l.stores.is_empty());
}

#[tokio::test]
async fn a_bad_zip_is_refused_before_any_agent_run() {
    let fake = Fake::new("claude");
    for bad in ["9411", "941100", "abcde", ""] {
        let err = fake
            .runner()
            .list_stores(AgentKind::Claude, bad)
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::Invalid, "{bad}");
    }
    assert_eq!(fake.runs(), 0);
}

#[tokio::test]
async fn codex_answers_through_its_last_message_file_and_events() {
    let fake = Fake::new("codex");
    // Run 1: the answer in the --output-last-message file; run 2: only in the JSONL events.
    fake.write(
        "out",
        "{\"type\":\"thread.started\"}\n{\"type\":\"turn.completed\"}\n",
    );
    fake.write("last.1", "{\"title\":\"Soup\",\"totalMinutes\":40}");
    let (dish, _) = fake
        .runner()
        .run_json::<Dish>(AgentKind::Codex, "Write a dish.", &[], &[])
        .await
        .unwrap();
    assert_eq!(dish.title, "Soup");
    let args = fake.args();
    assert!(args.contains("exec") && args.contains("--json"));

    let fake = Fake::new("codex");
    let event = json!({"type": "item.completed", "item": {"type": "agent_message", "text": "{\"title\":\"Stew\",\"totalMinutes\":50}"}});
    fake.write("out", &format!("{event}\n"));
    let (dish, _) = fake
        .runner()
        .run_json::<Dish>(AgentKind::Codex, "Write a dish.", &[], &[])
        .await
        .unwrap();
    assert_eq!(dish.title, "Stew");
}

#[tokio::test]
async fn codex_without_instacart_is_list_only() {
    let fake = Fake::new("codex");
    fake.write("out", "");
    fake.write(
        "last.1",
        &json!({"canReachInstacart": false, "toolsUsed": [], "retailers": [], "note": "I have no Instacart tool."})
            .to_string(),
    );
    let r = fake
        .runner()
        .check_instacart(AgentKind::Codex)
        .await
        .unwrap();
    assert_eq!(r.reach, InstacartReach::ListOnly);
    assert!(r.detail.contains("no Instacart tool"), "{}", r.detail);
    assert!(fake.prompt(1).contains("Instacart retailers"));
}

#[tokio::test]
async fn codex_signed_out() {
    let fake = Fake::new("codex");
    fake.write("err.1", "Error: Not logged in. Run `codex login`.\n");
    fake.write("exit.1", "1");
    let status = fake.runner().status(AgentKind::Codex).await;
    assert_eq!(status.signed_in, Some(false));
}

#[tokio::test]
async fn gemini_plain_text_answer_and_reach() {
    let fake = Fake::new("gemini");
    fake.write(
        "out",
        &json!({"canReachInstacart": true, "toolsUsed": ["instacart.retailers"], "retailers": ["Costco", "Safeway"], "note": "ok"})
            .to_string(),
    );
    let r = fake
        .runner()
        .check_instacart(AgentKind::Gemini)
        .await
        .unwrap();
    assert_eq!(r.reach, InstacartReach::FullCartFill);
    assert!(r.detail.contains("Costco"));
    assert!(fake.args().contains("-p"));
}

#[tokio::test]
async fn files_are_listed_in_the_prompt() {
    let fake = Fake::new("claude");
    fake.write("out", &claude_out(&[], "{}"));
    let frame = fake.path().join("frame-01.jpg");
    std::fs::write(&frame, b"jpeg").unwrap();
    let schema = schema_of::<Value>();
    let files = [frame.clone()];
    let req = RunRequest {
        prompt: "Read the frame.",
        schema: Some(&schema),
        files: &files,
        allowed_tools: &[],
    };
    fake.runner().run(AgentKind::Claude, req).await.unwrap();
    assert!(fake.prompt(1).contains(&frame.display().to_string()));
    assert!(fake.args().contains("--add-dir"));
}

#[tokio::test]
async fn gemini_failing_with_output_is_a_failure_not_signed_out() {
    let fake = Fake::new("gemini");
    // A signed-in Gemini prints this on every run; a quota error must not read as "not signed in".
    fake.write("out", "Partial banner text");
    fake.write("err.1", "Loaded cached credentials.\nQuota exceeded.\n");
    fake.write("exit.1", "1");
    let err = fake
        .runner()
        .run(AgentKind::Gemini, RunRequest::new("hi"))
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::AgentFailed, "{}", err.message);
}

#[tokio::test]
async fn signed_in_check_needs_an_ok() {
    let fake = Fake::new("gemini");
    fake.write(
        "out",
        "Loaded cached credentials.\nI'm afraid I can't do that.",
    );
    let status = fake.runner().status(AgentKind::Gemini).await;
    assert_eq!(
        status.signed_in, None,
        "not proven signed in, not proven signed out"
    );
}

#[tokio::test]
async fn a_run_that_hangs_times_out() {
    let fake = Fake::new("claude");
    fake.write("hang", "");
    let mut runner = fake.runner();
    runner.timeout = std::time::Duration::from_millis(500);
    let started = std::time::Instant::now();
    let err = runner
        .run(AgentKind::Claude, RunRequest::new("hi"))
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::AgentFailed);
    assert!(err.message.contains("didn't answer"), "{}", err.message);
    assert!(started.elapsed() < std::time::Duration::from_secs(10));
}

/// Ticket #54 (B7): HelloFork killed outright (SIGKILL: no guard, no `kill_on_drop` runs) doesn't leave its
/// Agent run behind: the run's watchdog sees HelloFork's end of its pipe close and ends the run's group.
#[test]
fn a_run_ends_when_hellofork_is_killed() {
    let fake = Fake::new("claude");
    fake.write("hang", "");
    let data = tempfile::tempdir().unwrap();
    let mut app = std::process::Command::new(env!("CARGO_BIN_EXE_hellofork-dev"))
        .arg("--data-dir")
        .arg(data.path())
        .args(["run", "claude", "Write this week's Menu."])
        .env("PATH", format!("{}:/usr/bin:/bin", fake.path().display()))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    assert!(
        wait_until(Duration::from_secs(20), || fake.pid(1).is_some()),
        "the run never started"
    );
    let pid = fake.pid(1).unwrap();
    assert!(alive(pid));
    app.kill().unwrap();
    app.wait().unwrap();
    assert!(
        wait_until(Duration::from_secs(10), || !alive(pid)),
        "the Agent run outlived HelloFork"
    );
}

/// Ticket #54 (B7, HK-44): a run HelloFork didn't live to end, watchdog or not, is ended at the next start
/// before its job is marked "closed while this ran". HelloFork A records its run and is then dropped without any
/// cleanup: its runtime is leaked mid-run, so no guard, `kill_on_drop` or record removal ever runs, and the
/// watchdog stays quiet (this process still holds its pipe), as after a crash on a platform without one.
#[test]
fn a_restart_ends_the_run_left_behind_and_fails_its_job() {
    let fake = Fake::new("claude");
    fake.write("hang", "");
    let data = tempfile::tempdir().unwrap();
    let at = "2026-11-30T10:00:00Z".to_string();
    let job = Job {
        id: "j_menu_cut_off".into(),
        kind: JobKind::Menu,
        status: JobStatus::Writing,
        step_label: "Writing your Menu".into(),
        progress: None,
        week: Some("2026-W49".into()),
        recipe_id: None,
        order_id: None,
        source_url: None,
        question: None,
        error: None,
        created_at: at.clone(),
        updated_at: at,
    };

    let first = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let pid = first.block_on(async {
        let core = Core::new(CoreConfig::new(data.path()));
        let store = core.store().await.unwrap().clone();
        store.save_job(&job).await.unwrap();
        let runner = fake.runner().recording_runs_in(Some(store.clone()));
        tokio::spawn(async move {
            let _ = runner
                .run(
                    AgentKind::Claude,
                    RunRequest::new("Write this week's Menu."),
                )
                .await;
        });
        let start = Instant::now();
        loop {
            let recorded = jobs::agent_runs(&store).await.unwrap();
            if let Some(pid) = fake.pid(1)
                && recorded.contains(&pid)
            {
                break pid;
            }
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "the run never started"
            );
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    });
    std::mem::forget(first);
    assert!(alive(pid));

    let second = tokio::runtime::Runtime::new().unwrap();
    second.block_on(async {
        let core = Core::new(CoreConfig::new(data.path()));
        let store = core.store().await.unwrap();
        assert!(
            wait_until(Duration::from_secs(10), || !alive(pid)),
            "the old Agent run is still running"
        );
        let got = store.job(&job.id).await.unwrap().unwrap();
        assert_eq!(got.status, JobStatus::Failed);
        assert_eq!(got.error.as_deref(), Some(jobs::CLOSED_WHILE_RUNNING));
        assert!(jobs::agent_runs(store).await.unwrap().is_empty());
    });
}

/// A run that ends leaves no record behind, and a record whose pid now belongs to another process (it started
/// at another time) never gets that process killed.
#[tokio::test]
async fn finished_runs_are_forgotten_and_a_reused_pid_is_left_alone() {
    let data = tempfile::tempdir().unwrap();
    let core = Core::new(CoreConfig::new(data.path()));
    let store = core.store().await.unwrap();
    let fake = Fake::new("claude");
    fake.write("out", &claude_out(&[], "ok"));
    let runner = fake.runner().recording_runs_in(Some(store.clone()));
    runner
        .run(AgentKind::Claude, RunRequest::new("hi"))
        .await
        .unwrap();
    let start = Instant::now();
    while !jobs::agent_runs(store).await.unwrap().is_empty() {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "the record stayed"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    // A process that isn't a run: recorded with a start time it never had, as when a pid is reused.
    let mut other = std::process::Command::new("/bin/sh")
        .args(["-c", "sleep 30"])
        .spawn()
        .unwrap();
    jobs::record_agent_run(store, other.id(), 1).await.unwrap();
    assert_eq!(jobs::end_left_behind_runs(store).await.unwrap(), 0);
    assert!(alive(other.id()), "a reused pid was killed");
    assert!(jobs::agent_runs(store).await.unwrap().is_empty());
    other.kill().unwrap();
    other.wait().unwrap();
}
