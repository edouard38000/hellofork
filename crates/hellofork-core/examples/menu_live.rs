//! Live check for Menu writing: saves a Plan, picks Claude Code (or `AGENT=codex|gemini`), calls `menu.writeMenu`
//! for this week through the core API and polls `menu.getMenu` until the cards and photos are in, like the Menu
//! screen does. Prints each card (title, protein, minutes, photo phrase, photo source) and writes
//! `target/menu-live.json` and `target/menu-live.html` (the cards with their photos) to look at.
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
    let core = Core::new(CoreConfig {
        data_dir: dir.clone(),
    });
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
    let mut html = String::from(
        "<!doctype html><meta charset=utf-8><title>Menu live check</title><style>body{font:16px system-ui;\
         margin:24px}main{display:grid;grid-template-columns:repeat(3,1fr);gap:24px}img{width:100%;\
         aspect-ratio:3/2;object-fit:cover;border-radius:4px}h3{margin:8px 0 4px}p{margin:0;color:#555}</style><main>",
    );
    for c in &menu.cards {
        let source = c
            .photo
            .as_ref()
            .map(|p| format!("{:?}", p.source))
            .unwrap_or_else(|| "none".into());
        println!(
            "- {} {} | {} | {} min | {} cal | photo \"{}\" → {}",
            c.title, c.subtitle, c.main_protein, c.total_minutes, c.calories, c.photo_query, source
        );
        let img = c
            .photo
            .as_ref()
            .and_then(|p| p.url.clone())
            .map(|u| format!("<img src=\"{u}\">"))
            .unwrap_or_default();
        html.push_str(&format!(
            "<section>{img}<h3>{}</h3><p>{}</p><p>{} min · {} cal · “{}”</p></section>",
            c.title, c.subtitle, c.total_minutes, c.calories, c.photo_query
        ));
    }
    html.push_str("</main>");
    std::fs::create_dir_all("target").ok();
    std::fs::write("target/menu-live.html", html).ok();
    std::fs::write(
        "target/menu-live.json",
        serde_json::to_string_pretty(&menu).unwrap(),
    )
    .ok();
    if keep.is_none() {
        std::fs::remove_dir_all(&dir).ok();
    }
}
