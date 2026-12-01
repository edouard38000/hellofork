//! The Order (ticket #10).
//! - Golden tests: the earlier shopping tool's real Fill Lists from its Target fills (2026-W46 to W48, `tests/fixtures/order/`,
//!   lifted from the earlier shopping tool `tests/fixtures/` on branch `lift-sources`) go through the Fill List rules and give
//!   what the earlier shopping tool's `test_cart_fill.py` replays asserted.
//! - The Store list: one working Instacart search link per Order line.
//! - The report: W48's real fill report read into added / already in cart / not found and the checkout link.
//! - The Order run against a fake Agent CLI: a cart with items asks first and nothing is written until the answer;
//!   an empty cart goes straight to the fill; the result is saved. Nothing here reaches Instacart.
#![cfg(unix)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use hellofork_core::Store as Db;
use hellofork_core::agent::{AgentRunner, Finder};
use hellofork_core::order::fill::norm;
use hellofork_core::order::{
    CLAUDE_CART_TOOL, FillLine, FillReport, FillSource, fill_list, order_result, run, store_list,
};
use hellofork_core::store::default_settings;
use hellofork_core::types::{
    AgentKind, BoxLine, CartAnswer, InstacartReach, Job, JobStatus, ReachCheck, Settings, Store,
    StoreSource, Unit, WeekBox,
};
use serde_json::{Value, json};

use crate::common::link_agent;

// ----- Golden tests: the earlier shopping tool's W46–W48 Fill Lists

fn fixture(name: &str) -> Value {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/order/{name}.json"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entries(week: &Value) -> Vec<Value> {
    week["lines"].as_array().unwrap().clone()
}

fn query(entry: &Value) -> &str {
    entry["query"].as_str().unwrap()
}

/// The Fill source that gave `entry`: its query as the name (else `name`), its `needs` as the amount (else 1).
/// (the earlier shopping tool's `w46_line`.)
fn source(entry: &Value, name: Option<&str>) -> FillSource {
    let needs = entry["needs"].as_str().unwrap_or("1");
    let mut parts = needs.split_whitespace();
    let amount: f64 = parts.next().unwrap().parse().unwrap();
    FillSource::new(name.unwrap_or(query(entry)), Some(amount), parts.next())
}

fn queries(list: &[FillLine]) -> Vec<String> {
    list.iter().map(|l| l.query.clone()).collect()
}

fn unique_in_order<'a>(items: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut seen = Vec::<String>::new();
    for i in items {
        if !seen.iter().any(|s| s == i) {
            seen.push(i.to_string());
        }
    }
    seen
}

fn as_json(line: &FillLine) -> Value {
    serde_json::to_value(line).unwrap()
}

/// The word a store sells a query by: the last one that isn't a part or piece of it (the earlier shopping tool's
/// `product_word`).
fn product_word(query: &str) -> String {
    const FORM_PARTS: &[&str] = &[
        "clove", "leaf", "peel", "rind", "slice", "sprig", "wedge", "zest",
    ];
    let words: Vec<String> = query.split_whitespace().map(norm).collect();
    words
        .iter()
        .rev()
        .find(|w| !FORM_PARTS.contains(&w.as_str()))
        .unwrap_or(words.last().unwrap())
        .clone()
}

#[test]
fn w46_gives_one_line_per_query_cleaned_and_keeps_every_found_product() {
    let week = fixture("fill_list_w46");
    let lines = entries(&week);
    let printed = fill_list(&lines.iter().map(|e| source(e, None)).collect::<Vec<_>>());
    let qs = queries(&printed);
    assert_eq!(
        qs.len(),
        63,
        "65 lines, two of them a second onion and tomatoes"
    );
    assert_eq!(unique_in_order(qs.iter().map(String::as_str)).len(), 63);

    let not_found = [
        "pita pockets",
        "campbell condensed golden mushroom soup",
        "fresh firm fish fillets",
        "diced red pepper",
        "chopped fresh cilantro",
        "chipotle salsa",
        "orange zest",
        "mesclun",
        "grated jicama",
        "catfish fillets",
        "sourdough roll",
        "giardiniera",
        "blackening seasoning",
        "dry white wine",
        "fresh lemon juice",
        "garlic clove",
        "smart balance light butter spread",
        "shredded cooked turkey",
    ]; // fmt: skip
    let cleaned: HashMap<&str, &str> = HashMap::from([
        ("fresh firm fish fillets", "fish fillets"),
        ("diced red pepper", "red bell pepper"),
        ("chopped fresh cilantro", "fresh cilantro"),
        ("orange zest", "orange"),
        ("grated jicama", "jicama"),
        ("fresh lemon juice", "lemon juice"),
        ("garlic clove", "garlic"),
        ("shredded cooked turkey", "cooked turkey"),
    ]);
    let before = unique_in_order(lines.iter().map(query));
    assert_eq!(before.len(), qs.len());
    let mut changed = HashMap::new();
    for (old, new) in before.iter().zip(&qs) {
        if old != new {
            changed.insert(old.as_str(), new.as_str());
        }
        if !not_found.contains(&old.as_str()) {
            // Quick-add found it: its product word stays.
            assert_eq!(
                old.split_whitespace().last(),
                new.split_whitespace().last(),
                "{old}"
            );
        }
    }
    assert_eq!(changed, cleaned);
    let at = |q: &str| as_json(&printed[qs.iter().position(|x| x == q).unwrap()]);
    assert_eq!(
        at("onion"),
        json!({"query": "onion", "count": 2}),
        "sold by the piece: both onions"
    );
    assert_eq!(
        at("tomatoes"),
        json!({"query": "tomatoes", "count": 1}),
        "one product covers each"
    );
}

#[test]
fn w47_gives_one_line_per_query_cleaned_and_keeps_every_product() {
    let week = fixture("fill_list_w47");
    let lines = entries(&week);
    let ingredients = HashMap::from([
        ("dill leaves", "fresh dill leaves"),
        ("bean sprout", "fresh bean sprout"),
    ]);
    let printed = fill_list(
        &lines
            .iter()
            .map(|e| source(e, ingredients.get(query(e)).copied()))
            .collect::<Vec<_>>(),
    );
    let qs = queries(&printed);
    let cleaned_map = HashMap::from([
        ("dill leaves", "fresh dill"),
        ("whole chicken breasts", "chicken breasts"),
        ("lemon slice", "lemon"),
        ("cilantro leaf", "cilantro"),
        ("bean sprout", "fresh bean sprout"),
    ]);
    let before: Vec<&str> = lines.iter().map(query).collect();
    let cleaned: Vec<&str> = before
        .iter()
        .map(|q| *cleaned_map.get(q).unwrap_or(q))
        .collect();
    assert_eq!(
        qs,
        unique_in_order(cleaned.iter().copied()),
        "only these change, in the Cart's order"
    );
    assert_eq!(
        qs.len(),
        52,
        "53 lines, whole chicken breasts the second chicken breasts"
    );
    for (old, new) in before.iter().zip(&cleaned) {
        assert_eq!(product_word(old), product_word(new), "{old}");
    }
    let chicken = &printed[qs.iter().position(|q| q == "chicken breasts").unwrap()];
    assert_eq!(
        as_json(chicken),
        json!({"query": "chicken breasts", "count": 1, "needs": "4"})
    );
}

#[test]
fn w48_gives_one_line_per_query_cleaned_and_keeps_every_product() {
    let week = fixture("fill_list_w48");
    let lines = entries(&week);
    let mut sources = Vec::new();
    for e in &lines {
        if query(e) == "salmon fillets" {
            // Its two Cart lines went in as one ("1 lb + 1 lb").
            sources.push(FillSource::new(
                "fresh salmon fillets",
                Some(1.0),
                Some("lb"),
            ));
            sources.push(FillSource::new("salmon fillets", Some(1.0), Some("lb")));
        } else {
            sources.push(source(e, None));
        }
    }
    let printed = fill_list(&sources);
    let qs = queries(&printed);
    let cleaned_map = HashMap::from([
        ("minced green onions", "green onions"),
        ("orange rind", "orange"),
        ("any kind cream soup", "cream soup"),
        ("red pepper", "red bell pepper"),
    ]);
    let before: Vec<&str> = lines.iter().map(query).collect();
    let cleaned: Vec<&str> = before
        .iter()
        .map(|q| *cleaned_map.get(q).unwrap_or(q))
        .collect();
    assert_eq!(qs, unique_in_order(cleaned.iter().copied()));
    assert_eq!(
        qs.len(),
        47,
        "49 lines, two merged into lines already there"
    );
    for (old, new) in before.iter().zip(&cleaned) {
        assert_eq!(product_word(old), product_word(new), "{old}");
    }
    let by_query: HashMap<&str, Value> = printed
        .iter()
        .map(|l| (l.query.as_str(), as_json(l)))
        .collect();
    assert_eq!(
        by_query["orange"],
        json!({"query": "orange", "count": 2}),
        "one for its rind, one for itself"
    );
    assert_eq!(
        by_query["green onions"],
        json!({"query": "green onions", "count": 1}),
        "a bunch covers both"
    );
    assert_eq!(
        by_query["red bell pepper"],
        json!({"query": "red bell pepper", "count": 1})
    );
    for e in &lines {
        let q = query(e);
        if !cleaned_map.contains_key(q) && q != "orange" && q != "green onions" {
            assert_eq!(by_query[q], *e, "{q} is unchanged");
        }
    }
}

// ----- The report

fn target() -> Store {
    Store {
        id: "target".into(),
        name: "Target".into(),
        logo_url: None,
        source: StoreSource::Instacart,
    }
}

#[test]
fn w48s_real_report_is_read_into_added_already_in_cart_not_found_and_the_link() {
    let week = fixture("fill_list_w48");
    let fill: Vec<FillLine> = serde_json::from_value(week["lines"].clone()).unwrap();
    // the earlier shopping tool writes snake_case: the Agent's report here is camelCase.
    let raw = fixture("fill_report_w48");
    let report: FillReport = serde_json::from_value(json!({
        "added": raw["added"],
        "alreadyInCart": raw["already_in_cart"],
        "notFound": raw["not_found"],
        "complete": raw["complete"],
        "checkoutUrl": raw["checkout_url"],
    }))
    .unwrap();
    let result = order_result(
        "2026-W48",
        &target(),
        AgentKind::Claude,
        &fill,
        &report,
        false,
    );

    let reported = report.added.len() + report.already_in_cart.len() + report.not_found.len();
    assert_eq!(
        result.added.len() + result.already_in_cart.len() + result.not_found.len(),
        fill.len()
    );
    assert!(reported <= fill.len());
    let tilapia = result
        .added
        .iter()
        .find(|a| a.search_phrase == "tilapia fillet")
        .unwrap();
    assert_eq!(
        tilapia.product.as_ref().unwrap().name,
        "Simply Balanced Frozen Farm Raised Tilapia Fillets"
    );
    assert_eq!(
        tilapia.product.as_ref().unwrap().size.as_deref(),
        Some("24 oz")
    );
    for q in report.not_found.iter() {
        let missed = result
            .not_found
            .iter()
            .find(|m| m.search_phrase == *q)
            .unwrap();
        assert!(
            missed
                .search_url
                .starts_with("https://www.instacart.com/store/target/s?k="),
            "{}",
            missed.search_url
        );
    }
    for q in report.already_in_cart.iter() {
        assert!(
            result.already_in_cart.iter().any(|m| m.search_phrase == *q),
            "{q}"
        );
    }
    // W48's report gave no checkout link: the button opens the Store's Instacart page instead (#101).
    assert!(report.checkout_url.is_none());
    assert_eq!(
        result.checkout_url.as_deref(),
        Some("https://www.instacart.com/store/target/storefront")
    );
    assert_eq!(result.complete, report.complete && reported == fill.len());
    assert!(!result.cart_emptied);
}

#[test]
fn a_line_the_report_leaves_out_is_not_found_and_the_order_incomplete() {
    let fill = fill_list(&[
        FillSource::new("garlic", Some(1.0), None),
        FillSource::new("jasmine rice", Some(1.0), Some("cup")),
    ]);
    let report: FillReport = serde_json::from_value(json!({
        "added": [{"query": "Garlic", "count": 1, "product": {"name": "Garlic", "size": "1 head"}},
                  {"query": "something else", "count": 1, "product": null}],
        "alreadyInCart": [], "notFound": [], "complete": true,
        "checkoutUrl": "https://evil.example/checkout"
    }))
    .unwrap();
    let result = order_result(
        "2026-W49",
        &target(),
        AgentKind::Claude,
        &fill,
        &report,
        true,
    );
    assert_eq!(result.added.len(), 1);
    assert_eq!(result.added[0].search_phrase, "garlic");
    assert_eq!(result.not_found.len(), 1);
    assert_eq!(
        result.not_found[0].search_url,
        "https://www.instacart.com/store/target/s?k=jasmine+rice"
    );
    assert!(!result.complete);
    // The Agent's link isn't on instacart.com: never kept, the Store's Instacart page stands in (#101).
    assert_eq!(
        result.checkout_url.as_deref(),
        Some("https://www.instacart.com/store/target/storefront"),
        "only an Instacart link is kept"
    );
    assert!(result.cart_emptied);
}

/// A Fill List line standing for several Box lines (one query) records every one of them, whatever happened.
#[test]
fn a_merged_fill_list_line_records_every_box_line_it_stands_for() {
    let b = WeekBox {
        week: "2026-W49".into(),
        people: 2,
        recipe_ids: vec!["r_1".into(), "r_2".into()],
        lines: vec![
            line("Onion", "onion", Some(1.0), Unit::Count, false),
            line("Onion", "onion", Some(0.5), Unit::Cup, false),
            line("Garlic", "garlic", Some(5.0), Unit::Clove, false),
            line("Lemons", "lemons", Some(2.0), Unit::Count, false),
            line("Lemons", "lemons", Some(1.0), Unit::Tbsp, false),
            line("Honey", "honey", Some(2.0), Unit::Tbsp, false),
            line("Honey", "honey", Some(1.0), Unit::Tsp, false),
            line("Salt", "salt", None, Unit::ToTaste, true),
        ],
        price_estimate: None,
    };
    let fill = fill_list(&run::fill_sources(&b));
    assert_eq!(queries(&fill), ["onion", "garlic", "lemons", "honey"]);
    let report: FillReport = serde_json::from_value(json!({
        "added": [{"query": "onion", "count": 1, "product": {"name": "Yellow Onion", "size": null}},
                  {"query": "garlic", "count": 1, "product": null}],
        "alreadyInCart": ["lemons"],
        "notFound": ["honey"],
        "complete": true,
        "checkoutUrl": null
    }))
    .unwrap();
    let result = order_result(
        "2026-W49",
        &target(),
        AgentKind::Claude,
        &fill,
        &report,
        false,
    );
    let ids = |lines: Vec<&str>| lines.into_iter().map(String::from).collect::<Vec<_>>();
    assert_eq!(
        result
            .added
            .iter()
            .map(|a| a.line_id.clone())
            .collect::<Vec<_>>(),
        ids(vec!["onion|count", "onion|cup", "garlic|clove"])
    );
    assert!(result.added[..2].iter().all(|a| a.search_phrase == "onion"
        && a.product.as_ref().map(|p| p.name.as_str()) == Some("Yellow Onion")));
    assert_eq!(
        result
            .already_in_cart
            .iter()
            .map(|m| m.line_id.clone())
            .collect::<Vec<_>>(),
        ids(vec!["lemons|count", "lemons|tbsp"])
    );
    assert_eq!(
        result
            .not_found
            .iter()
            .map(|m| m.line_id.clone())
            .collect::<Vec<_>>(),
        ids(vec!["honey|tbsp", "honey|tsp"])
    );
    assert!(result.complete);
    // Every Order line of the Box is recorded once; the Pantry's salt is not.
    let mut recorded: Vec<String> = result
        .added
        .iter()
        .map(|a| a.line_id.clone())
        .chain(result.already_in_cart.iter().map(|m| m.line_id.clone()))
        .chain(result.not_found.iter().map(|m| m.line_id.clone()))
        .collect();
    recorded.sort();
    let mut order: Vec<String> = b
        .lines
        .iter()
        .filter(|l| !l.pantry)
        .map(|l| l.id.clone())
        .collect();
    order.sort();
    assert_eq!(recorded, order);
}

// ----- The Store list

fn line(name: &str, phrase: &str, amount: Option<f64>, unit: Unit, pantry: bool) -> BoxLine {
    BoxLine {
        id: format!("{name}|{unit:?}").to_lowercase(),
        name: name.into(),
        icon: String::new(),
        amount,
        unit,
        recipe_ids: vec!["r_1".into()],
        pantry,
        pantry_set_by_you: false,
        checked: false,
        search_phrase: phrase.into(),
        count: 1,
        needs: None,
        price_usd: None,
    }
}

fn week_box() -> WeekBox {
    WeekBox {
        week: "2026-W49".into(),
        people: 2,
        recipe_ids: vec!["r_1".into()],
        lines: vec![
            line("Garlic", "garlic", Some(5.0), Unit::Clove, false),
            line("Jasmine rice", "jasmine rice", Some(1.5), Unit::Cup, false),
            line("Lemons", "lemons", Some(2.0), Unit::Count, false),
            line(
                "French's Dijon mustard",
                "french's dijon mustard",
                Some(1.0),
                Unit::Tbsp,
                false,
            ),
            line("Salt", "salt", None, Unit::ToTaste, true),
        ],
        price_estimate: None,
    }
}

#[test]
fn the_store_list_has_one_working_search_link_per_order_line() {
    let list = store_list(&week_box(), Some(&target()));
    assert_eq!(list.week, "2026-W49");
    assert_eq!(list.items.len(), 4, "the Pantry's salt stays out");
    for item in &list.items {
        let url = reqwest::Url::parse(&item.search_url).unwrap();
        assert_eq!(url.scheme(), "https");
        assert_eq!(url.host_str(), Some("www.instacart.com"));
        assert_eq!(url.path(), "/store/target/s");
        let k: Vec<(String, String)> = url.query_pairs().into_owned().collect();
        assert_eq!(k, vec![("k".to_string(), item.search_phrase.clone())]);
    }
    let mustard = list
        .items
        .iter()
        .find(|i| i.name == "French's Dijon mustard")
        .unwrap();
    assert_eq!(
        mustard.search_url,
        "https://www.instacart.com/store/target/s?k=french%27s+dijon+mustard"
    );
    assert_eq!(list.items[0].search_phrase, "garlic");
    // Without a Store: all of Instacart.
    let anywhere = store_list(&week_box(), None);
    assert_eq!(
        anywhere.items[0].search_url,
        "https://www.instacart.com/store/s?k=garlic"
    );
}

// ----- The Order run against a fake Agent CLI

const INSTACART: &[&str] = &[
    "Read",
    "mcp__claude_ai_Instacart__cart",
    "mcp__claude_ai_Instacart__retailers",
    "mcp__claude_ai_Instacart__search_products",
];

/// The Order job uses one process-wide "one Order at a time" lock: these tests take turns.
static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

struct Fake {
    dir: tempfile::TempDir,
}

impl Fake {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        link_agent(dir.path(), "claude");
        Self { dir }
    }
    fn runner(&self) -> AgentRunner {
        AgentRunner::with_finder(Finder::with_dirs(vec![
            self.dir.path().to_path_buf(),
            PathBuf::from("/usr/bin"),
            PathBuf::from("/bin"),
        ]))
    }
    /// The Agent's answer for its n-th run, as Claude Code's stream-json.
    fn answer(&self, n: usize, answer: Value) {
        self.answer_text(n, &answer.to_string());
    }
    fn answer_text(&self, n: usize, text: &str) {
        let out = format!(
            "{}\n{}\n{}\n",
            json!({"type": "system", "subtype": "init", "tools": INSTACART}),
            json!({"type": "assistant", "message": {"content": [{"type": "text", "text": text}]}}),
            json!({"type": "result", "subtype": "success", "is_error": false, "result": text}),
        );
        std::fs::write(self.dir.path().join(format!("out.{n}")), out).unwrap();
    }
    fn runs(&self) -> usize {
        (1..)
            .take_while(|n| self.dir.path().join(format!("run.{n}")).exists())
            .count()
    }
    fn prompt(&self, n: usize) -> String {
        std::fs::read_to_string(self.dir.path().join(format!("prompt.{n}"))).unwrap()
    }
    fn args(&self, n: usize) -> Vec<String> {
        std::fs::read_to_string(self.dir.path().join(format!("args.{n}")))
            .unwrap()
            .lines()
            .map(String::from)
            .collect()
    }
}

fn settings() -> Settings {
    Settings {
        agent: Some(AgentKind::Claude),
        reach: Some(ReachCheck {
            agent: AgentKind::Claude,
            reach: InstacartReach::FullCartFill,
            detail: "fake".into(),
            setup: None,
            checked_at: "2026-11-30T09:00:00Z".into(),
        }),
        store: Some(target()),
        ..default_settings()
    }
}

/// The job once its status is one of `want` (the run goes on in the background).
async fn wait_for(db: &Db, id: &str, want: &[JobStatus]) -> Job {
    for _ in 0..400 {
        let job = db.job(id).await.unwrap().unwrap();
        if want.contains(&job.status) {
            return job;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!(
        "job {id} never reached {want:?}: {:?}",
        db.job(id).await.unwrap()
    );
}

/// The fill report for this Box's Fill List: every line added but the last, which isn't found.
fn report_for(week_box: &WeekBox) -> Value {
    let fill = fill_list(&run::fill_sources(week_box));
    let (last, rest) = fill.split_last().unwrap();
    json!({
        "added": rest.iter().map(|l| json!({"query": l.query, "count": l.count, "product": {"name": format!("Good {}", l.query), "size": "1 ct"}})).collect::<Vec<_>>(),
        "alreadyInCart": [],
        "notFound": [last.query],
        "complete": true,
        "checkoutUrl": "https://www.instacart.com/store/checkout_v3"
    })
}

const FINAL: &[JobStatus] = &[JobStatus::Done, JobStatus::Failed, JobStatus::Cancelled];

#[tokio::test]
async fn a_cart_with_items_asks_first_and_nothing_is_written_until_yes() {
    let _turn = TURN.lock().await;
    let fake = Fake::new();
    fake.answer(
        1,
        json!({"itemCount": 3, "items": ["Oat milk", "Bananas", "Eggs"]}),
    );
    let week_box = week_box();
    fake.answer(2, report_for(&week_box));
    let db = Db::in_memory().await.unwrap();

    let job = run::start(db.clone(), fake.runner(), &week_box, &settings())
        .await
        .unwrap();
    let waiting = wait_for(&db, &job.id, &[JobStatus::WaitingForYou, JobStatus::Failed]).await;
    assert_eq!(
        waiting.status,
        JobStatus::WaitingForYou,
        "{:?}",
        waiting.error
    );
    let q = waiting.question.unwrap();
    assert_eq!(q.item_count, 3);
    assert_eq!(q.items, ["Oat milk", "Bananas", "Eggs"]);

    // Only the look at the cart ran: it was told not to change anything, with the cart tool alone.
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(fake.runs(), 1);
    let look = fake.prompt(1);
    assert!(look.contains("must not change the cart"));
    assert!(look.contains("never check out"));
    assert!(
        !look.contains("\"quantity\""),
        "no lines to add in the look"
    );
    let args = fake.args(1);
    let tools = &args[args.iter().position(|a| a == "--allowedTools").unwrap() + 1];
    assert_eq!(tools, CLAUDE_CART_TOOL);
    assert!(db.latest_order("2026-W49").await.unwrap().is_none());

    // Yes, keep them: the one fill run, then the saved result.
    let filling = run::answer(db.clone(), fake.runner(), &job.id, CartAnswer::KeepItems)
        .await
        .unwrap();
    assert_eq!(filling.status, JobStatus::FillingCart);
    assert!(filling.question.is_none());
    let done = wait_for(&db, &job.id, FINAL).await;
    assert_eq!(done.status, JobStatus::Done, "{:?}", done.error);
    assert_eq!(fake.runs(), 2);
    let fill = fake.prompt(2);
    assert!(fill.contains("Make exactly ONE call"));
    assert!(fill.contains("Never check out"));
    assert!(fill.contains("Do not empty the cart"));
    assert!(fill.contains("\"query\": \"garlic\""));
    assert!(
        !fill.contains("\"query\": \"salt\""),
        "Pantry items stay out"
    );
    let args = fake.args(2);
    assert_eq!(
        args[args.iter().position(|a| a == "--allowedTools").unwrap() + 1],
        CLAUDE_CART_TOOL
    );

    let result = db.latest_order("2026-W49").await.unwrap().unwrap();
    assert_eq!(done.order_id.as_deref(), Some(result.id.as_str()));
    assert_eq!(result.added.len(), 3);
    assert_eq!(
        result.added[0].product.as_ref().unwrap().name,
        "Good garlic"
    );
    assert_eq!(result.not_found.len(), 1);
    assert!(
        result.not_found[0]
            .search_url
            .starts_with("https://www.instacart.com/store/target/s?k=")
    );
    assert_eq!(
        result.checkout_url.as_deref(),
        Some("https://www.instacart.com/store/checkout_v3")
    );
    assert!(result.complete);
    assert!(!result.cart_emptied);
}

#[tokio::test]
async fn emptying_the_cart_first_is_asked_for_in_the_one_fill_call() {
    let _turn = TURN.lock().await;
    let fake = Fake::new();
    fake.answer(1, json!({"itemCount": 1, "items": ["Oat milk"]}));
    let week_box = week_box();
    fake.answer(2, report_for(&week_box));
    let db = Db::in_memory().await.unwrap();
    let job = run::start(db.clone(), fake.runner(), &week_box, &settings())
        .await
        .unwrap();
    wait_for(&db, &job.id, &[JobStatus::WaitingForYou]).await;
    run::answer(db.clone(), fake.runner(), &job.id, CartAnswer::EmptyCart)
        .await
        .unwrap();
    assert_eq!(wait_for(&db, &job.id, FINAL).await.status, JobStatus::Done);
    assert!(fake.prompt(2).contains("set clear_cart to true"));
    assert!(
        db.latest_order("2026-W49")
            .await
            .unwrap()
            .unwrap()
            .cart_emptied
    );
}

#[tokio::test]
async fn stopping_at_the_question_writes_nothing() {
    let _turn = TURN.lock().await;
    let fake = Fake::new();
    fake.answer(1, json!({"itemCount": 2, "items": ["Oat milk", "Bananas"]}));
    let db = Db::in_memory().await.unwrap();
    let job = run::start(db.clone(), fake.runner(), &week_box(), &settings())
        .await
        .unwrap();
    wait_for(&db, &job.id, &[JobStatus::WaitingForYou]).await;
    let stopped = run::answer(db.clone(), fake.runner(), &job.id, CartAnswer::Cancel)
        .await
        .unwrap();
    assert_eq!(stopped.status, JobStatus::Cancelled);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(fake.runs(), 1, "no fill run");
    assert!(db.latest_order("2026-W49").await.unwrap().is_none());
    // A second answer is refused.
    assert!(
        run::answer(db.clone(), fake.runner(), &job.id, CartAnswer::KeepItems)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn an_empty_cart_goes_straight_to_the_fill() {
    let _turn = TURN.lock().await;
    let fake = Fake::new();
    fake.answer(1, json!({"itemCount": 0, "items": []}));
    let week_box = week_box();
    fake.answer(2, report_for(&week_box));
    let db = Db::in_memory().await.unwrap();
    let job = run::start(db.clone(), fake.runner(), &week_box, &settings())
        .await
        .unwrap();
    let done = wait_for(&db, &job.id, FINAL).await;
    assert_eq!(done.status, JobStatus::Done, "{:?}", done.error);
    assert_eq!(fake.runs(), 2);
    assert_eq!(done.progress.map(|p| (p.done, p.total)), Some((4, 4)));
    assert!(done.step_label.contains("3 of 4"));
}

#[tokio::test]
async fn a_new_order_replaces_one_still_waiting_and_a_running_one_blocks() {
    let _turn = TURN.lock().await;
    let fake = Fake::new();
    fake.answer(1, json!({"itemCount": 1, "items": ["Oat milk"]}));
    fake.answer(2, json!({"itemCount": 1, "items": ["Oat milk"]}));
    let db = Db::in_memory().await.unwrap();
    let first = run::start(db.clone(), fake.runner(), &week_box(), &settings())
        .await
        .unwrap();
    wait_for(&db, &first.id, &[JobStatus::WaitingForYou]).await;
    let second = run::start(db.clone(), fake.runner(), &week_box(), &settings())
        .await
        .unwrap();
    assert_eq!(
        db.job(&first.id).await.unwrap().unwrap().status,
        JobStatus::Cancelled
    );
    wait_for(&db, &second.id, &[JobStatus::WaitingForYou]).await;
    run::answer(db.clone(), fake.runner(), &second.id, CartAnswer::Cancel)
        .await
        .unwrap();
}

#[tokio::test]
async fn an_order_needs_full_cart_fill_a_store_and_something_to_buy() {
    let _turn = TURN.lock().await;
    let fake = Fake::new();
    let db = Db::in_memory().await.unwrap();
    let mut list_only = settings();
    list_only.reach.as_mut().unwrap().reach = InstacartReach::ListOnly;
    assert!(
        run::start(db.clone(), fake.runner(), &week_box(), &list_only)
            .await
            .is_err()
    );
    let no_store = Settings {
        store: None,
        ..settings()
    };
    assert!(
        run::start(db.clone(), fake.runner(), &week_box(), &no_store)
            .await
            .is_err()
    );
    let mut all_pantry = week_box();
    all_pantry.lines.iter_mut().for_each(|l| l.pantry = true);
    assert!(
        run::start(db.clone(), fake.runner(), &all_pantry, &settings())
            .await
            .is_err()
    );
    assert_eq!(fake.runs(), 0);
}

#[test]
fn the_prompts_forbid_checkout_and_any_cart_write_outside_the_order_run() {
    use hellofork_core::agent::prompts::{ORDER_CART_CHECK, ORDER_FILL};
    let look = ORDER_CART_CHECK.render(&[("store", "Target")]);
    for must in [
        "must not change the cart",
        "Never add, remove, clear or change anything",
        "never check out",
        "never pay",
        "Do not use any other tool",
    ] {
        assert!(look.contains(must), "{must}");
    }
    let fill = ORDER_FILL.render(&[("store", "Target"), ("clear", ""), ("lines", "[]")]);
    for must in [
        "it is the only time you may write to their cart",
        "Make exactly ONE call",
        "Never check out, never place an order, never pay",
        "Never search for products",
        "The one call above is the only write",
        "That call must change nothing",
        "use no other tool",
    ] {
        assert!(fill.contains(must), "{must}");
    }
}

#[test]
fn the_rules_read_the_ingredient_name_not_the_search_phrase() {
    // As cart_fill.py: "minced garlic" is sold as the jar (#139), though the Box's search phrase dropped "minced".
    let mut b = week_box();
    b.lines = vec![
        line("Minced garlic", "garlic", Some(1.0), Unit::Tbsp, false),
        line(
            "Chopped fresh cilantro",
            "fresh cilantro",
            Some(0.25),
            Unit::Cup,
            false,
        ),
    ];
    let qs = queries(&fill_list(&run::fill_sources(&b)));
    assert_eq!(qs, ["minced garlic", "fresh cilantro"]);
    let list = store_list(&b, Some(&target()));
    assert_eq!(list.items[0].search_phrase, "minced garlic");
    assert_eq!(list.items[0].name, "Minced garlic");
}

#[tokio::test]
async fn a_fill_report_that_isnt_json_is_rewritten_without_the_cart_tool() {
    let _turn = TURN.lock().await;
    let fake = Fake::new();
    fake.answer(1, json!({"itemCount": 0, "items": []}));
    let week_box = week_box();
    fake.answer_text(2, "Done! I added everything to your Target cart.");
    fake.answer(3, report_for(&week_box));
    let db = Db::in_memory().await.unwrap();
    let job = run::start(db.clone(), fake.runner(), &week_box, &settings())
        .await
        .unwrap();
    let done = wait_for(&db, &job.id, FINAL).await;
    assert_eq!(done.status, JobStatus::Done, "{:?}", done.error);
    assert_eq!(fake.runs(), 3);
    // The fill had the cart tool; the rewrite had none and was told not to touch the cart.
    assert!(fake.args(2).iter().any(|a| a == CLAUDE_CART_TOOL));
    let rewrite_args = fake.args(3);
    assert!(!rewrite_args.iter().any(|a| a == "--allowedTools"));
    let tools_at = rewrite_args.iter().position(|a| a == "--tools").unwrap();
    assert_eq!(rewrite_args[tools_at + 1], "", "the rewrite gets no tool");
    let denied_at = rewrite_args
        .iter()
        .position(|a| a == "--disallowedTools")
        .unwrap();
    assert!(rewrite_args[denied_at + 1].contains(CLAUDE_CART_TOOL));
    let rewrite = fake.prompt(3);
    assert!(rewrite.contains("do NOT call any tool"));
    assert!(rewrite.contains("Done! I added everything"));
    assert!(!rewrite.contains("Make exactly ONE call"));
    assert_eq!(
        db.latest_order("2026-W49")
            .await
            .unwrap()
            .unwrap()
            .added
            .len(),
        3
    );
}

#[tokio::test]
async fn two_answers_fill_the_cart_once() {
    let _turn = TURN.lock().await;
    let fake = Fake::new();
    fake.answer(1, json!({"itemCount": 1, "items": ["Oat milk"]}));
    let week_box = week_box();
    fake.answer(2, report_for(&week_box));
    let db = Db::in_memory().await.unwrap();
    let job = run::start(db.clone(), fake.runner(), &week_box, &settings())
        .await
        .unwrap();
    wait_for(&db, &job.id, &[JobStatus::WaitingForYou]).await;
    let (a, b) = tokio::join!(
        run::answer(db.clone(), fake.runner(), &job.id, CartAnswer::KeepItems),
        run::answer(db.clone(), fake.runner(), &job.id, CartAnswer::EmptyCart),
    );
    assert_eq!(
        [a.is_ok(), b.is_ok()].iter().filter(|ok| **ok).count(),
        1,
        "{a:?} {b:?}"
    );
    assert_eq!(wait_for(&db, &job.id, FINAL).await.status, JobStatus::Done);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(fake.runs(), 2, "one look, one fill");
}

/// LIVE: writes to the real Instacart cart through the person's Claude Code. Never runs by default; run it only
/// with the cart owner's yes:
///   HELLOFORK_LIVE_STORE=Safeway HELLOFORK_LIVE_ANSWER=keep_items \
///     cargo test -p hellofork-core --test it order::live_order_fills_a_two_line_box -- --ignored --nocapture
/// It quick-adds "garlic" and "lemons" at that Store. If the cart already has items it answers
/// HELLOFORK_LIVE_ANSWER (keep_items, empty_cart or cancel; default cancel). It prints the job and the OrderResult.
/// It never checks out or pays.
#[tokio::test]
#[ignore = "live: writes to the real Instacart cart"]
async fn live_order_fills_a_two_line_box() {
    let _turn = TURN.lock().await;
    let store_name = std::env::var("HELLOFORK_LIVE_STORE").expect("set HELLOFORK_LIVE_STORE");
    let reply: CartAnswer = serde_json::from_value(json!(
        std::env::var("HELLOFORK_LIVE_ANSWER").unwrap_or_else(|_| "cancel".into())
    ))
    .expect("HELLOFORK_LIVE_ANSWER: keep_items, empty_cart or cancel");
    let mut live = settings();
    live.store = Some(Store {
        id: store_name.clone(),
        name: store_name,
        logo_url: None,
        source: StoreSource::Instacart,
    });
    let mut b = week_box();
    b.lines.retain(|l| l.name == "Garlic" || l.name == "Lemons");
    let runner = AgentRunner::from_env();
    let db = Db::in_memory().await.unwrap();
    let job = run::start(db.clone(), runner.clone(), &b, &live)
        .await
        .unwrap();
    let wait = |want: &'static [JobStatus]| {
        let db = db.clone();
        let id = job.id.clone();
        async move {
            loop {
                let j = db.job(&id).await.unwrap().unwrap();
                if want.contains(&j.status) {
                    return j;
                }
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
        }
    };
    let mut j = wait(&[
        JobStatus::WaitingForYou,
        JobStatus::Done,
        JobStatus::Failed,
        JobStatus::Cancelled,
    ])
    .await;
    println!(
        "after the cart check: {}",
        serde_json::to_string_pretty(&j).unwrap()
    );
    if j.status == JobStatus::WaitingForYou {
        run::answer(db.clone(), runner, &job.id, reply)
            .await
            .unwrap();
        j = wait(FINAL).await;
    }
    println!("final: {}", serde_json::to_string_pretty(&j).unwrap());
    if let Some(result) = db.latest_order(&b.week).await.unwrap() {
        println!("result: {}", serde_json::to_string_pretty(&result).unwrap());
    }
}
