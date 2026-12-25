//! Pictures (ticket #104): every dish gets an SVG card drawn from its own main ingredients and colours, every
//! ingredient an icon from the bundled Noto Emoji set (or the generic jar), and none of it needs the network.
//! Covers: the same Recipe always draws the same picture and two different Recipes draw different ones; every
//! Demo and fixture Recipe's picture shows that recipe (its dish, its main protein, only foods it names); every
//! ingredient of the 24 Demo recipes gets an icon; the bundled icon files match the core's table, carry no
//! script, and ship with their licence; the screens' fixtures hold the pictures the core works out.

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

use hellofork_core::agent::demo;
use hellofork_core::pictures::{self, GENERIC, ICONS, PLATE};
use hellofork_core::types::*;
use serde_json::{Value, json};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture<T: serde::de::DeserializeOwned>(name: &str) -> T {
    let path = root().join("src/data/fixtures").join(name);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn the_same_recipe_draws_the_same_picture_and_different_recipes_differ() {
    let set = demo::recipes();
    assert_eq!(set.len(), 24, "the Demo recipe set");
    let drawn: Vec<DishPicture> = set.iter().map(pictures::recipe_picture).collect();
    for (r, p) in set.iter().zip(&drawn) {
        // Again, and from a copy: the same picture every time.
        let again = r.clone();
        assert_eq!(&pictures::recipe_picture(&again), p);
        assert!(!p.icons.is_empty() && p.icons.len() <= pictures::MAX_ICONS);
        assert_ne!(p.icons, [PLATE], "{} draws from its ingredients", r.title);
        for colour in [&p.background, &p.accent] {
            assert!(
                colour.len() == 7 && colour.starts_with('#'),
                "{}: {colour}",
                r.title
            );
        }
        assert!(p.turn < 360);
    }
    for (i, a) in drawn.iter().enumerate() {
        for (j, b) in drawn.iter().enumerate().skip(i + 1) {
            assert_ne!(a, b, "{} and {}", set[i].title, set[j].title);
        }
    }
    // Most cards differ by what they show, not only by their turn.
    let shown: HashSet<&Vec<String>> = drawn.iter().map(|p| &p.icons).collect();
    assert!(
        shown.len() >= 20,
        "{} distinct icon sets of 24",
        shown.len()
    );
}

#[test]
fn a_recipe_and_its_card_draw_the_same_picture() {
    let r = &demo::recipes()[0];
    let mut recipe = Recipe {
        id: "r_x".into(),
        draft: r.clone(),
        picture: DishPicture::default(),
        ingredient_icons: BTreeMap::new(),
        warnings: vec![],
        origin: Origin::Agent {
            agent: AgentKind::Demo,
        },
        created_at: "2026-12-01T00:00:00Z".into(),
    };
    pictures::dress_recipe(&mut recipe);
    let card = hellofork_core::video::card_for(&recipe.id, &recipe.draft, recipe.origin.clone());
    assert_eq!(card.picture, recipe.picture);
    assert_eq!(recipe.ingredient_icons.len(), r.ingredients.len());
}

/// The Demo recipes and the screens' fixture Recipes.
fn every_known_recipe() -> Vec<RecipeDraft> {
    let fixtures: Vec<Recipe> = fixture("recipes.json");
    demo::recipes()
        .iter()
        .cloned()
        .chain(fixtures.into_iter().map(|r| r.draft))
        .collect()
}

#[test]
fn every_known_recipes_picture_shows_that_recipe() {
    let mut from_ingredients = Vec::new();
    for r in every_known_recipe() {
        let p = pictures::recipe_picture(&r);
        let t = &r.title;
        assert_ne!(p.icons, [PLATE], "{t}: never the generic plate");
        // The main protein's icon, when the table has one; every main protein here has one.
        let protein = pictures::named_on_a_dish(&r.main_protein);
        let protein = protein
            .last()
            .unwrap_or_else(|| panic!("{t}: {} has no icon", r.main_protein));
        // Ticket #158: a main protein the Recipe uses ground ("turkey" and "Ground turkey") is the mince.
        let ground = r.ingredients.iter().any(|i| {
            pictures::known_icon(&i.name) == Some("ground_meat")
                && i.name
                    .to_lowercase()
                    .contains(&r.main_protein.to_lowercase())
        });
        let protein = if ground { &"ground_meat" } else { protein };
        assert!(
            p.icons.iter().any(|i| i == protein),
            "{t}: {:?} lacks {protein}",
            p.icons
        );
        // The centre is food, never a bare container ("Rice Bowl" centres its protein).
        assert!(
            !pictures::CONTAINERS.contains(&p.icons[0].as_str()),
            "{t}: {} in the centre",
            p.icons[0]
        );
        if t.to_lowercase().contains("bowl") {
            assert_eq!(p.icons[0], *protein, "{t}: a bowl centres its protein");
        }
        // A title naming its base (orzo, risotto, noodles) centres it over a cheese main.
        let protein_is_cheese =
            pictures::by_name(protein).is_some_and(|i| i.role != pictures::Role::Protein);
        if protein_is_cheese
            && let Some(base) = pictures::named_on_a_dish(t)
                .into_iter()
                .find(|n| ["pasta", "noodles", "rice"].contains(n))
        {
            assert_eq!(p.icons[0], base, "{t}: the base in the centre");
        }
        // The dish the title names comes first.
        if let Some(kind) = pictures::named_on_a_dish(t)
            .into_iter()
            .find(|n| pictures::by_name(n).is_some_and(|i| i.role == pictures::Role::Dish))
        {
            assert_eq!(p.icons[0], kind, "{t}: the dish first");
        }
        // The subtitle names at least one food the picture can show.
        assert!(
            pictures::named_on_a_dish(&r.subtitle)
                .iter()
                .any(|n| pictures::by_name(n).is_some_and(|i| i.role != pictures::Role::Flavour)),
            "{t}: {} names no side",
            r.subtitle
        );
        // Every icon is a food the recipe names.
        let mut named: HashSet<&str> = HashSet::new();
        for text in [&r.title, &r.subtitle, &r.main_protein] {
            named.extend(pictures::named(text));
        }
        for i in &r.ingredients {
            named.extend(pictures::named(&i.name));
        }
        for icon in &p.icons {
            assert!(
                named.contains(icon.as_str()),
                "{t}: {icon} is not in the recipe"
            );
        }
        if p != pictures::dish(t, &r.subtitle, &r.main_protein) {
            from_ingredients.push(t.clone());
        }
    }
    println!(
        "recipes drawn from their ingredient list: {}",
        from_ingredients.len()
    );
    if std::env::var_os("PRINT_DISH_PICTURES").is_some() {
        for r in demo::recipes() {
            println!(
                "PICTURE\t{}\t{}",
                r.title,
                serde_json::to_string(&pictures::recipe_picture(r)).unwrap()
            );
        }
    }
}

#[test]
fn every_demo_ingredient_gets_an_icon() {
    let mut unknown = Vec::new();
    for r in demo::recipes() {
        for i in &r.ingredients {
            match pictures::known_icon(&i.name) {
                Some(name) => assert!(pictures::by_name(name).is_some(), "{name}"),
                None => unknown.push(format!("{}: {}", r.title, i.name)),
            }
            // The fallback is a clear generic jar, never an empty name.
            assert!(!pictures::icon(&i.name).is_empty());
        }
    }
    assert!(
        unknown.is_empty(),
        "these fall back to the {GENERIC}: {unknown:#?}"
    );
}

#[test]
fn the_bundled_icons_match_the_table_and_ship_their_licence() {
    let dir = root().join("src/assets/icons");
    let mut on_disk = HashSet::new();
    let mut total = 0u64;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if let Some(stem) = name.strip_suffix(".svg") {
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(text.trim_start().starts_with("<svg"), "{name}");
            let lower = text.to_lowercase();
            for bad in [
                "<script",
                "javascript:",
                "onload",
                "<foreignobject",
                "href=\"http",
            ] {
                assert!(!lower.contains(bad), "{name} holds {bad}");
            }
            total += text.len() as u64;
            on_disk.insert(stem.to_string());
        }
    }
    let table: HashSet<String> = ICONS.iter().map(|i| i.name.to_string()).collect();
    assert_eq!(on_disk, table, "one SVG per icon in the core's table");
    assert!(total < 400_000, "the icons stay small: {total} bytes");
    let licence = std::fs::read_to_string(dir.join("LICENSE")).unwrap();
    assert!(licence.contains("Apache License"));
    let readme = std::fs::read_to_string(dir.join("README.md")).unwrap();
    for i in ICONS {
        // ticket #141: an icon drawn for HelloFork says so in the README, as a Noto one names its file.
        let source = match i.source {
            pictures::Source::Noto(codepoint) => format!("emoji_u{codepoint}.svg"),
            pictures::Source::Drawn => format!("| `{}.svg` | drawn for HelloFork |", i.name),
        };
        assert!(
            readme.contains(&source),
            "the README names the source of {}",
            i.name
        );
    }
}

/// The pictures the core works out for the screens' fixtures, as the fixtures should hold them.
fn expected() -> Value {
    let menu: Menu = fixture("menu.json");
    let mut recipes: Vec<Recipe> = fixture("recipes.json");
    let week_box: WeekBox = fixture("box.json");
    // A card whose Recipe is written shows that Recipe's picture, as the store gives it.
    let cards: BTreeMap<String, DishPicture> = menu
        .cards
        .iter()
        .map(|c| {
            let picture = match recipes.iter().find(|r| r.id == c.id) {
                Some(r) => pictures::recipe_picture(&r.draft),
                None => pictures::dish(&c.title, &c.subtitle, &c.main_protein),
            };
            (c.id.clone(), picture)
        })
        .collect();
    let recipes: BTreeMap<String, Value> = recipes
        .iter_mut()
        .map(|r| {
            pictures::dress_recipe(r);
            (
                r.id.clone(),
                json!({
                    "picture": r.picture,
                    "ingredientIcons": r.ingredient_icons,
                    // ticket #148: each step's picture.
                    "stepPictures": r.draft.steps.iter().map(|s| &s.picture).collect::<Vec<_>>(),
                }),
            )
        })
        .collect();
    let lines: BTreeMap<String, String> = week_box
        .lines
        .iter()
        .map(|l| (l.id.clone(), pictures::icon(&l.name).to_string()))
        .collect();
    json!({"cards": cards, "recipes": recipes, "boxLines": lines})
}

#[test]
fn the_fixtures_hold_the_cores_pictures() {
    let want = expected();
    if std::env::var_os("UPDATE_FIXTURE_PICTURES").is_some() {
        let out =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/fixture-pictures.json");
        std::fs::create_dir_all(out.parent().unwrap()).unwrap();
        std::fs::write(&out, serde_json::to_string_pretty(&want).unwrap()).unwrap();
    }
    let menu: Value = fixture("menu.json");
    for c in menu["cards"].as_array().unwrap() {
        let id = c["id"].as_str().unwrap();
        assert_eq!(c["picture"], want["cards"][id], "menu.json {id}");
    }
    let recipes: Value = fixture("recipes.json");
    for r in recipes.as_array().unwrap() {
        let id = r["id"].as_str().unwrap();
        assert_eq!(
            r["picture"], want["recipes"][id]["picture"],
            "recipes.json {id}"
        );
        assert_eq!(
            r["ingredientIcons"], want["recipes"][id]["ingredientIcons"],
            "recipes.json {id}"
        );
        // ticket #148: the fixture steps hold the core's Step pictures (absent on a step with none).
        let steps: Vec<Value> = r["steps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s.get("picture").cloned().unwrap_or(Value::Null))
            .collect();
        assert_eq!(
            Value::Array(steps),
            want["recipes"][id]["stepPictures"],
            "recipes.json {id} steps"
        );
    }
    let week_box: Value = fixture("box.json");
    for l in week_box["lines"].as_array().unwrap() {
        let id = l["id"].as_str().unwrap();
        assert_eq!(l["icon"], want["boxLines"][id], "box.json {id}");
    }
}

#[tokio::test]
async fn a_card_whose_words_name_no_food_shows_its_written_recipes_mains() {
    let store = hellofork_core::Store::in_memory().await.unwrap();
    store.start_menu("2026-W50", None).await.unwrap();
    let mut recipe: Recipe = fixture::<Vec<Recipe>>("recipes.json").remove(0);
    recipe.draft.title = "Grandma's Special".into();
    recipe.draft.subtitle = "with Her Secret Sauce".into();
    recipe.draft.main_protein = String::new();
    let card = hellofork_core::video::card_for(&recipe.id, &recipe.draft, recipe.origin.clone());
    let mut words_only = card.clone();
    pictures::dress_card(&mut words_only);
    assert_eq!(
        words_only.picture.icons,
        [PLATE],
        "the card's words name no food"
    );
    store.add_card("2026-W50", &card).await.unwrap();
    store.save_recipe(&recipe).await.unwrap();

    let shown = store.card("2026-W50", &recipe.id).await.unwrap().unwrap();
    let written = store.recipe(&recipe.id).await.unwrap().unwrap();
    assert_eq!(shown.picture, written.picture);
    assert_eq!(
        shown.picture.icons,
        ["chicken", "broccoli", "rice", "honey"]
    );
    let menu = store.menu("2026-W50").await.unwrap();
    assert_eq!(menu.cards[0].picture, written.picture);
}

#[tokio::test]
async fn a_pexels_key_saved_before_is_forgotten() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("secrets")).unwrap();
    std::fs::write(dir.path().join("secrets/pexels-key"), "old key").unwrap();
    let core = hellofork_core::Core::new(hellofork_core::CoreConfig::new(dir.path()));
    core.store().await.unwrap();
    assert!(!dir.path().join("secrets/pexels-key").exists());
}
