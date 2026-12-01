//! Live check for Menu writing: saves a Plan, picks Claude Code (or `AGENT=codex|gemini`), calls `menu.writeMenu`
//! for this week through the core API and polls `menu.getMenu` until the cards are in, like the Menu
//! screen does. Prints each card (title, protein, minutes, the icons its picture draws) and writes
//! `target/menu-live.json` to look at.
//!
//!     cargo run -p hellofork-core --example menu_live
//!
//! Uses a temp data folder, so it never touches the app's data; set `HELLOFORK_DATA_DIR` to keep the result
//! (e.g. to open it with `hellofork-dev --data-dir`).

use std::time::{Duration, Instant};

use hellofork_core::types::{Menu, MenuStatus};
use hellofork_core::{Core, CoreConfig, weeks};
use serde_json::json;

#[tokio::main]
async fn main() {
    let keep = std::env::var_os("HELLOFORK_DATA_DIR").map(std::path::PathBuf::from);
    let dir = keep.clone().unwrap_or_else(|| {
        std::env::temp_dir().join(format!("hellofork-menu-live-{}", std::process::id()))
    });
    let core = Core::new(CoreConfig::new(dir.clone()));
    let agent = std::env::var("AGENT").unwrap_or_else(|_| "claude".into());
    core.call(
        "menu.savePlan",
        json!({"plan": {
            "preferences": ["meat_and_veggies", "quick_and_easy"],
            "people": 2,
            "recipesPerWeek": 3,
            "avoidAllergens": ["peanuts"],
            "avoidIngredients": ["mushrooms"],
            "notes": "We like it a little spicy."
        }}),
    )
    .await
    .expect("savePlan");
    core.call(
        "settings.update",
        json!({"patch": {"agent": agent, "onboarded": true}}),
    )
    .await
    .expect("settings.update");

    let week = weeks::week_id(weeks::today());
    let started = Instant::now();
    let job = core
        .call("menu.writeMenu", json!({"week": week}))
        .await
        .expect("writeMenu");
    println!("job {} started", job["id"]);
    let menu: Menu = loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let menu: Menu = serde_json::from_value(
            core.call("menu.getMenu", json!({"week": week}))
                .await
                .expect("getMenu"),
        )
        .unwrap();
        if menu.status != MenuStatus::Writing {
            break menu;
        }
    };
    let job = core
        .call("jobs.get", json!({"id": job["id"]}))
        .await
        .unwrap();
    println!(
        "{:?} in {:.0}s: {}",
        menu.status,
        started.elapsed().as_secs_f64(),
        job["stepLabel"]
    );
    if let Some(e) = job["error"].as_str() {
        println!("error: {e}");
    }
    for c in &menu.cards {
        println!(
            "- {} {} | {} | {} min | {} cal | picture {}",
            c.title,
            c.subtitle,
            c.main_protein,
            c.total_minutes,
            c.calories,
            c.picture.icons.join(", ")
        );
    }
    std::fs::create_dir_all("target").ok();
    std::fs::write(
        "target/menu-live.json",
        serde_json::to_string_pretty(&menu).unwrap(),
    )
    .ok();
    if keep.is_none() {
        std::fs::remove_dir_all(&dir).ok();
    }
}
