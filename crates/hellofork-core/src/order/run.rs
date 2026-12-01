//! The Order run: the only time HelloFork writes to the person's Instacart cart, and only through their Agent's
//! own Instacart tool (ADR-004: Claude Code with the claude.ai Instacart connector). HelloFork never checks out
//! or pays: the person opens the checkout link and does that on Instacart.
//!
//! One Order is a Job (`kind: order`):
//!
//! 1. `checking_cart`: a read-only Agent run looks at the Store's cart (`prompts/order_cart_check.v1.txt`).
//! 2. A cart with items: `waiting_for_you`, with a [`CartQuestion`]. Nothing is written until the person answers
//!    (`order.answer`): `cancel` stops, `keep_items` adds the Box on top, `empty_cart` empties it first.
//! 3. `filling_cart`: one Agent run quick-adds the Fill List ([`super::fill`]) in one cart call and reports what
//!    went in (`prompts/order_fill.v1.txt`, answered as [`FillReport`]).
//! 4. `done`: the [`OrderResult`] is saved through storage; `order.getResult` reads it back.
//!
//! Both runs are held to Claude's Instacart cart tool (`crate::agent::claude_tool_args`): `--tools ToolSearch`
//! takes every other built-in tool away (Read, Bash, WebFetch...), `--disallowedTools` the Instacart retailers and
//! product search tools, and `--allowedTools` pre-approves the cart tool. `--allowedTools` alone would take
//! nothing away. The person's other connectors' tools stay listed, but a `-p` run refuses them unless the
//! person's own Claude settings allow them. The prompts forbid every other tool and any write outside the one
//! fill call. Codex and Gemini get no tool list at all: there the prompt is the only limit.
//!
//! The fill run is never retried with the cart tool: a report that isn't valid JSON is rewritten by a second run
//! with no tools (`prompts/order_report.v1.txt`; `NO_TOOLS`: for Claude, `--tools ""` and every Instacart tool
//! denied), so the cart is written once.

use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::fill::{FillLine, FillSource, fill_list, norm};
use super::links::{search_url, store_url};
use crate::agent::prompts::{JSON_ONLY, ORDER_CART_CHECK, ORDER_FILL, ORDER_REPORT};
use crate::agent::{AgentRunner, NO_TOOLS, RunRequest, extract_json, schema_of};
use crate::error::{CoreError, ErrorCode, Result};
use crate::store::{Store as Db, now};
use crate::types::{
    AddedLine, AgentKind, CartAnswer, CartQuestion, InstacartReach, Job, JobKind, JobStatus,
    MissedLine, OrderResult, Product, Progress, Settings, Store, StoreList, StoreListItem, Unit,
    WeekBox, WeekId,
};

/// Claude Code's name for the claude.ai Instacart connector's cart tool: the one tool an Order run may use.
pub const CLAUDE_CART_TOOL: &str = "mcp__claude_ai_Instacart__cart";

/// What the Agent answers after looking at the cart (read-only).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CartCheck {
    /// How many items the cart holds (0 when empty).
    pub item_count: u32,
    /// The items' names as the cart shows them.
    pub items: Vec<String>,
}

/// One Fill List line the Agent reports added, with the product quick-add picked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReportedAdd {
    /// The query exactly as HelloFork gave it.
    pub query: String,
    pub count: u32,
    /// The product's name and size exactly as the cart tool's result gave them, or null.
    pub product: Option<Product>,
}

/// The Agent's Order output: what went in, what didn't, and the checkout link. What the Agent said, never checked
/// with Instacart.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FillReport {
    /// The queries quick-add put in the cart.
    pub added: Vec<ReportedAdd>,
    /// The queries quick-add found but that didn't change the cart (the product was already there).
    pub already_in_cart: Vec<String>,
    /// The queries quick-add couldn't find.
    pub not_found: Vec<String>,
    /// True when every query was tried.
    pub complete: bool,
    /// The checkout link the cart tool gave, or null. Never opened by the Agent.
    pub checkout_url: Option<String>,
}

/// An Order waiting for the person's answer, or running: kept in memory (a restart forgets it, and the person
/// presses Order again).
#[derive(Debug, Clone)]
struct Pending {
    week: WeekId,
    store: Store,
    agent: AgentKind,
    fill: Vec<FillLine>,
}

static PENDING: LazyLock<Mutex<HashMap<String, Pending>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
/// The Order jobs not finished yet: one at a time, since each writes to the same cart.
static ACTIVE: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The unit as the Fill List rules read it ("clove", "cup"; `None` for a plain count or to taste).
fn unit_text(unit: Unit) -> Option<&'static str> {
    Some(match unit {
        Unit::G => "g",
        Unit::Oz => "oz",
        Unit::Lb => "lb",
        Unit::Ml => "ml",
        Unit::FlOz => "fl oz",
        Unit::Cup => "cup",
        Unit::Tbsp => "tbsp",
        Unit::Tsp => "tsp",
        Unit::Clove => "clove",
        Unit::Can => "can",
        Unit::Pinch => "pinch",
        Unit::Count | Unit::ToTaste => return None,
    })
}

/// The Box's Order lines (not Pantry) as Fill List sources. Like the earlier shopping tool's `cart_fill.py`, the rules read
/// the ingredient's own name ("minced garlic" stays the jar), not the Box's search phrase, which already dropped
/// preparation words.
pub fn fill_sources(week_box: &WeekBox) -> Vec<FillSource> {
    week_box
        .lines
        .iter()
        .filter(|l| !l.pantry)
        .map(|l| FillSource {
            line_id: l.id.clone(),
            name: l.name.to_lowercase(),
            quantity: l.amount,
            unit: unit_text(l.unit).map(String::from),
        })
        .collect()
}

/// The Store list: one Instacart search link per Order line, no Agent run.
pub fn store_list(week_box: &WeekBox, store: Option<&Store>) -> StoreList {
    let items = week_box
        .lines
        .iter()
        .filter(|l| !l.pantry)
        .map(|l| {
            let source = FillSource {
                line_id: l.id.clone(),
                name: l.name.to_lowercase(),
                quantity: l.amount,
                unit: unit_text(l.unit).map(String::from),
            };
            let query = super::fill::query_of(&source);
            StoreListItem {
                line_id: l.id.clone(),
                name: l.name.clone(),
                quantity_label: match l.amount {
                    Some(a) => crate::shopping::amount_label(a, l.unit),
                    None => "1".to_string(),
                },
                search_url: search_url(store, &query),
                search_phrase: query,
            }
        })
        .collect();
    StoreList {
        week: week_box.week.clone(),
        store: store.cloned(),
        items,
    }
}

/// The Order's result from the Agent's report, read against the Fill List it was given, in the list's order: one
/// entry per Box line, so a Fill List line that stands for several Box lines (one search query) records each of
/// them, with the same search, product and count. A line the report doesn't name counts as not found (and the
/// Order as incomplete); a query the report names that isn't on the list is ignored.
pub fn order_result(
    pending_week: &str,
    store: &Store,
    agent: AgentKind,
    fill: &[FillLine],
    report: &FillReport,
    cart_emptied: bool,
) -> OrderResult {
    let added: HashMap<String, &ReportedAdd> =
        report.added.iter().map(|a| (norm(&a.query), a)).collect();
    let already: HashSet<String> = report.already_in_cart.iter().map(|q| norm(q)).collect();
    let missing: HashSet<String> = report.not_found.iter().map(|q| norm(q)).collect();
    let mut result = OrderResult {
        id: format!("o_{}_{}", pending_week.replace('-', "_"), unique()),
        week: pending_week.to_string(),
        store: store.clone(),
        agent,
        added: Vec::new(),
        not_found: Vec::new(),
        already_in_cart: Vec::new(),
        cart_emptied,
        complete: report.complete,
        checkout_url: Some(checkout_or_store(report.checkout_url.as_deref(), store)),
        finished_at: now(),
    };
    for line in fill {
        let key = norm(&line.query);
        // A Fill List built without Box lines (the golden weeks) still gets its one entry.
        let line_ids: &[String] = if line.line_ids.is_empty() {
            &[String::new()]
        } else {
            &line.line_ids
        };
        let missed = |line_id: &String| MissedLine {
            line_id: line_id.clone(),
            search_phrase: line.query.clone(),
            search_url: search_url(Some(store), &line.query),
        };
        if let Some(a) = added.get(&key) {
            let product = a.product.clone().filter(|p| !p.name.trim().is_empty());
            for line_id in line_ids {
                result.added.push(AddedLine {
                    line_id: line_id.clone(),
                    search_phrase: line.query.clone(),
                    count: if a.count == 0 { line.count } else { a.count },
                    product: product.clone(),
                });
            }
        } else if already.contains(&key) {
            result.already_in_cart.extend(line_ids.iter().map(missed));
        } else {
            if !missing.contains(&key) {
                result.complete = false;
            }
            result.not_found.extend(line_ids.iter().map(missed));
        }
    }
    result
}

/// The link the screen opens for the person to review and pay: the Agent's checkout link when [`checkout_link`]
/// keeps it, else the Store's Instacart page ([`store_url`]). Never a link the filter rejected.
pub fn checkout_or_store(url: Option<&str>, store: &Store) -> String {
    checkout_link(url).unwrap_or_else(|| store_url(store))
}

/// Only an https link on instacart.com is kept: the screen opens it in the person's browser.
fn checkout_link(url: Option<&str>) -> Option<String> {
    let url = reqwest::Url::parse(url?.trim()).ok()?;
    let host = url.host_str()?.to_ascii_lowercase();
    (url.scheme() == "https" && (host == "instacart.com" || host.ends_with(".instacart.com")))
        .then(|| url.to_string())
}

fn unique() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    format!(
        "{}{}",
        chrono::Utc::now().timestamp_millis(),
        N.fetch_add(1, Ordering::Relaxed)
    )
}

fn new_job(id: String, week: &str, status: JobStatus, step_label: &str) -> Job {
    let t = now();
    Job {
        id,
        kind: JobKind::Order,
        status,
        step_label: step_label.to_string(),
        progress: None,
        week: Some(week.to_string()),
        recipe_id: None,
        order_id: None,
        source_url: None,
        question: None,
        error: None,
        created_at: t.clone(),
        updated_at: t,
    }
}

/// The Fill List as the prompt gives it: one JSON object per line (query, count).
/// The most quick-add takes for one line.
const MAX_QUANTITY: u32 = 100;

fn fill_json(fill: &[FillLine]) -> String {
    let lines: Vec<serde_json::Value> = fill
        .iter()
        .map(|l| serde_json::json!({"query": l.query, "quantity": l.count.clamp(1, MAX_QUANTITY)}))
        .collect();
    serde_json::to_string_pretty(&lines).unwrap_or_default()
}

/// What the Order run may do: the Instacart cart tool and nothing else (Claude Code; the other Agents use their
/// own Instacart tool as their own settings allow).
fn order_tools(kind: AgentKind) -> &'static [&'static str] {
    if kind == AgentKind::Claude {
        &[CLAUDE_CART_TOOL]
    } else {
        &[]
    }
}

/// `order.start`: checks the Order can run, saves a queued Order job and starts the cart check in the background.
pub async fn start(
    db: Db,
    runner: AgentRunner,
    week_box: &WeekBox,
    settings: &Settings,
) -> Result<Job> {
    let agent = settings.agent.ok_or_else(|| {
        CoreError::new(
            ErrorCode::Invalid,
            "Choose your AI in Settings before ordering.",
        )
    })?;
    let full = settings
        .reach
        .as_ref()
        .is_some_and(|r| r.agent == agent && r.reach == InstacartReach::FullCartFill);
    if !full {
        return Err(CoreError::new(
            ErrorCode::Invalid,
            "Your AI can't fill an Instacart cart: use the Store list instead.",
        ));
    }
    let store = settings.store.clone().ok_or_else(|| {
        CoreError::new(
            ErrorCode::Invalid,
            "Pick your Instacart Store before ordering.",
        )
    })?;
    let fill = fill_list(&fill_sources(week_box));
    if fill.is_empty() {
        return Err(CoreError::new(
            ErrorCode::Invalid,
            "Nothing to order: every line of this Box is in your Pantry.",
        ));
    }
    // An Order still waiting on the cart question has written nothing: a new Order replaces it.
    let waiting: Vec<String> = lock(&ACTIVE).iter().cloned().collect();
    for old in waiting {
        let Some(mut job) = db.job(&old).await? else {
            continue;
        };
        // Taking its Pending entry is the claim: an answer racing this one finds nothing to fill.
        if job.status == JobStatus::WaitingForYou && lock(&PENDING).remove(&old).is_some() {
            job.status = JobStatus::Cancelled;
            job.question = None;
            job.step_label = "Replaced by a new Order. Nothing was added to your cart.".into();
            job.updated_at = now();
            db.save_job(&job).await?;
            finish(&old);
        }
    }
    let id = format!("j_order_{}", unique());
    {
        let mut active = lock(&ACTIVE);
        if !active.is_empty() {
            return Err(CoreError::new(
                ErrorCode::Invalid,
                "An Order is already running. Wait for it to finish.",
            ));
        }
        active.insert(id.clone());
    }
    let job = new_job(
        id.clone(),
        &week_box.week,
        JobStatus::Queued,
        "Getting your Order ready",
    );
    if let Err(e) = db.save_job(&job).await {
        lock(&ACTIVE).remove(&id);
        return Err(e);
    }
    lock(&PENDING).insert(
        id.clone(),
        Pending {
            week: week_box.week.clone(),
            store,
            agent,
            fill,
        },
    );
    tokio::spawn(check_cart(db, runner, job.clone()));
    Ok(job)
}

/// `order.answer`: the person's reply to the cart question. Only a job waiting for it takes one.
pub async fn answer(db: Db, runner: AgentRunner, job_id: &str, reply: CartAnswer) -> Result<Job> {
    let mut job = db
        .job(job_id)
        .await?
        .ok_or_else(|| CoreError::new(ErrorCode::NotFound, format!("job {job_id} not found")))?;
    if job.kind != JobKind::Order || job.status != JobStatus::WaitingForYou {
        return Err(CoreError::new(
            ErrorCode::Invalid,
            "This Order isn't waiting for an answer.",
        ));
    }
    // Taking the Pending entry is the claim: of two answers (or an answer and a new Order), only one gets it, so
    // the cart is filled once.
    let Some(pending) = lock(&PENDING).remove(job_id) else {
        if lock(&ACTIVE).contains(job_id) {
            return Err(CoreError::new(
                ErrorCode::Invalid,
                "This Order was already answered.",
            ));
        }
        // A new Order just replaced it: read what that left.
        let now_job = db.job(job_id).await?;
        if let Some(j) = now_job.filter(|j| j.status != JobStatus::WaitingForYou) {
            return Ok(j);
        }
        // Forgotten by a restart: nothing was written, so it can just stop.
        job.status = JobStatus::Failed;
        job.question = None;
        job.error = Some(crate::jobs::CLOSED_WHILE_RUNNING.into());
        job.updated_at = now();
        db.save_job(&job).await?;
        lock(&ACTIVE).remove(job_id);
        return Ok(job);
    };
    job.question = None;
    job.updated_at = now();
    if reply == CartAnswer::Cancel {
        job.status = JobStatus::Cancelled;
        job.step_label = "Stopped. Nothing was added to your cart.".into();
        let saved = db.save_job(&job).await;
        finish(job_id);
        saved?;
        return Ok(job);
    }
    let empty_first = reply == CartAnswer::EmptyCart;
    filling(&mut job, &pending);
    if let Err(e) = db.save_job(&job).await {
        finish(job_id);
        return Err(e);
    }
    tokio::spawn(fill_cart(db, runner, job.clone(), pending, empty_first));
    Ok(job)
}

fn finish(job_id: &str) {
    lock(&PENDING).remove(job_id);
    lock(&ACTIVE).remove(job_id);
}

fn filling(job: &mut Job, pending: &Pending) {
    let n = pending.fill.len() as u32;
    job.status = JobStatus::FillingCart;
    job.step_label = format!(
        "Adding {n} item{} to your {} cart",
        if n == 1 { "" } else { "s" },
        pending.store.name
    );
    job.progress = Some(Progress { done: 0, total: n });
}

async fn fail(db: &Db, mut job: Job, why: String) {
    job.status = JobStatus::Failed;
    job.question = None;
    job.step_label = "The Order stopped".into();
    job.error = Some(why);
    job.updated_at = now();
    let _ = db.save_job(&job).await;
    finish(&job.id);
}

/// Ends the Order's in-memory state when a background run stops, however it stops (a panic included), unless
/// the run handed the Order on to the person's answer.
struct Finish {
    id: String,
    armed: bool,
}

impl Drop for Finish {
    fn drop(&mut self) {
        if self.armed {
            finish(&self.id);
        }
    }
}

async fn check_cart(db: Db, runner: AgentRunner, mut job: Job) {
    let mut guard = Finish {
        id: job.id.clone(),
        armed: true,
    };
    let Some(pending) = lock(&PENDING).get(&job.id).cloned() else {
        return;
    };
    job.status = JobStatus::CheckingCart;
    job.step_label = format!("Looking at your {} cart", pending.store.name);
    job.updated_at = now();
    if db.save_job(&job).await.is_err() {
        finish(&job.id);
        return;
    }
    let prompt = ORDER_CART_CHECK.render(&[("store", &pending.store.name)]);
    let check = runner
        .run_json::<CartCheck>(pending.agent, &prompt, &[], order_tools(pending.agent))
        .await;
    let check = match check {
        Ok((check, _)) => check,
        Err(e) => return fail(&db, job, e.message).await,
    };
    let count = check.item_count.max(check.items.len() as u32);
    if count > 0 {
        job.status = JobStatus::WaitingForYou;
        job.step_label = format!("Your {} cart already has items", pending.store.name);
        job.question = Some(CartQuestion {
            item_count: count,
            items: check.items.into_iter().take(10).collect(),
        });
        job.updated_at = now();
        if db.save_job(&job).await.is_ok() {
            // Waiting on the person: `order.answer` (or a new Order) takes it from here.
            guard.armed = false;
        }
        return;
    }
    lock(&PENDING).remove(&job.id);
    filling(&mut job, &pending);
    job.updated_at = now();
    if db.save_job(&job).await.is_err() {
        finish(&job.id);
        return;
    }
    fill_cart(db, runner, job, pending, false).await;
}

async fn fill_cart(db: Db, runner: AgentRunner, mut job: Job, pending: Pending, empty_first: bool) {
    let _guard = Finish {
        id: job.id.clone(),
        armed: true,
    };
    let clear = if empty_first {
        "The person said yes to emptying the cart first: set clear_cart to true in that one call."
    } else {
        "Do not empty the cart: leave clear_cart unset. Everything already in the cart stays."
    };
    let prompt = ORDER_FILL.render(&[
        ("store", &pending.store.name),
        ("clear", clear),
        ("lines", &fill_json(&pending.fill)),
    ]);
    let report = fill_run(&runner, &pending, &prompt).await;
    let report = match report {
        Ok(report) => report,
        Err(e) => return fail(&db, job, e.message).await,
    };
    let result = order_result(
        &pending.week,
        &pending.store,
        pending.agent,
        &pending.fill,
        &report,
        empty_first,
    );
    if let Err(e) = db.save_order(&result).await {
        return fail(&db, job, e.message).await;
    }
    // Counted in Fill List lines (what the Agent was asked to add), not in the Box lines they stand for.
    let n = pending.fill.len() as u32;
    let added: HashSet<&str> = result
        .added
        .iter()
        .map(|a| a.search_phrase.as_str())
        .collect();
    job.status = JobStatus::Done;
    job.step_label = format!(
        "{} of {n} added to your {} cart",
        added.len(),
        pending.store.name
    );
    job.progress = Some(Progress { done: n, total: n });
    job.order_id = Some(result.id.clone());
    job.updated_at = now();
    let _ = db.save_job(&job).await;
    finish(&job.id);
}

/// The one fill run with the cart tool, then (only if its report isn't valid JSON) one rewrite with no tools.
async fn fill_run(runner: &AgentRunner, pending: &Pending, prompt: &str) -> Result<FillReport> {
    let schema = serde_json::to_string_pretty(&schema_of::<FillReport>()).unwrap_or_default();
    let prompt = format!(
        "{}\n\n{}",
        prompt.trim_end(),
        JSON_ONLY.render(&[("schema", &schema)])
    );
    let mut req = RunRequest::new(&prompt);
    req.allowed_tools = order_tools(pending.agent);
    let out = runner.run(pending.agent, req).await?;
    let parsed = extract_json(&out.text)
        .and_then(|v| serde_json::from_value::<FillReport>(v).map_err(|e| e.to_string()));
    if let Ok(report) = parsed {
        return Ok(report);
    }
    let previous: String = out.text.trim().chars().take(12_000).collect();
    let repair = ORDER_REPORT.render(&[("store", &pending.store.name), ("previous", &previous)]);
    let (report, _) = runner
        .run_json::<FillReport>(pending.agent, &repair, &[], NO_TOOLS)
        .await?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_instacart_https_checkout_links_are_kept() {
        assert_eq!(
            checkout_link(Some("https://www.instacart.com/store/checkout_v3")).as_deref(),
            Some("https://www.instacart.com/store/checkout_v3")
        );
        assert!(checkout_link(Some("http://www.instacart.com/store/checkout")).is_none());
        assert!(checkout_link(Some("https://instacart.com.evil.example/checkout")).is_none());
        assert!(checkout_link(Some("javascript:alert(1)")).is_none());
        assert!(checkout_link(None).is_none());
    }

    #[test]
    fn a_rejected_or_missing_checkout_link_falls_back_to_the_store_page() {
        let costco = Store {
            id: "costco".into(),
            name: "Costco".into(),
            logo_url: None,
            source: crate::types::StoreSource::Instacart,
        };
        assert_eq!(
            checkout_or_store(Some("https://www.instacart.com/store/checkout_v3"), &costco),
            "https://www.instacart.com/store/checkout_v3"
        );
        for bad in [
            None,
            Some("http://www.instacart.com/store/checkout"),
            Some("https://instacart.com.evil.example/checkout"),
            Some("javascript:alert(1)"),
        ] {
            assert_eq!(
                checkout_or_store(bad, &costco),
                "https://www.instacart.com/store/costco/storefront",
                "{bad:?}"
            );
        }
    }
}
