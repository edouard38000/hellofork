//! Step pictures (ticket #148): every step of a Recipe the core hands the screens gets the tool or action it names,
//! with up to 3 of its own ingredients; a "Serve" step the Recipe's Dish picture; a step with ingredients but no
//! tool just those ingredients; a step with neither nothing. Decided by the core from the step's words and
//! `ingredientIds`, with no Agent call.
//! Covers, through `Core::call`: the cases of the ticket (sear chicken, boil pasta, roast vegetables, chop onion,
//! whisk eggs, serve, season to taste, nothing named); the same Recipe always draws the same pictures; a Recipe
//! stored without them gets them; the Demo recipes have a picture on at least 80% of their steps; the Agent is never
//! asked for them, and the screens' contract schema has them.

use hellofork_core::agent::demo;
use hellofork_core::pictures::{self, ACTIONS, Action, GENERIC, ICONS};
use hellofork_core::types::*;
use hellofork_core::{Core, CoreConfig};
use serde_json::{Value, json};

fn line(id: &str, name: &str, pantry: bool) -> Ingredient {
    Ingredient {
        id: id.into(),
        name: name.into(),
        amount: Some(1.0),
        unit: Unit::Count,
        pantry,
        note: None,
        contains: vec![],
    }
}

fn step(index: u32, title: Option<&str>, text: &str, ids: &[&str]) -> Step {
    Step {
        index,
        title: title.map(str::to_string),
        text: text.into(),
        ingredient_ids: ids.iter().map(|s| s.to_string()).collect(),
        timer_minutes: None,
        picture: None,
    }
}

fn recipe(id: &str, draft: RecipeDraft) -> Recipe {
    Recipe {
        id: id.into(),
        draft,
        picture: DishPicture::default(),
        ingredient_icons: Default::default(),
        warnings: vec![],
        origin: Origin::Agent {
            agent: AgentKind::Claude,
        },
        created_at: "2026-12-01T00:00:00Z".into(),
    }
}

/// A Recipe with these ingredients and steps, the rest as any Agent might write it.
fn draft(ingredients: Vec<Ingredient>, steps: Vec<Step>) -> RecipeDraft {
    let mut d = demo::recipes()[0].clone();
    d.title = "Weeknight Chicken Pasta".into();
    d.subtitle = "with Roasted Carrots & Broccoli".into();
    d.main_protein = "chicken".into();
    d.ingredients = ingredients;
    d.steps = steps;
    d
}

async fn core_with(recipes: &[Recipe]) -> (tempfile::TempDir, Core) {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::new(CoreConfig::new(dir.path()));
    let store = core.store().await.unwrap();
    for r in recipes {
        store.save_recipe(r).await.unwrap();
    }
    (dir, core)
}

async fn get(core: &Core, id: &str) -> Recipe {
    let v = core.call("recipe.get", json!({ "id": id })).await.unwrap();
    serde_json::from_value(v).unwrap()
}

fn tool(tool: &str, mark: Option<&str>, ingredients: &[&str]) -> Option<StepPicture> {
    Some(StepPicture::Tool {
        tool: tool.into(),
        mark: mark.map(str::to_string),
        ingredients: ingredients.iter().map(|s| s.to_string()).collect(),
    })
}

fn the_ticket_recipe() -> Recipe {
    let ingredients = vec![
        line("chicken", "Boneless skinless chicken breasts", false),
        line("pasta", "Penne pasta", false),
        line("carrot", "Carrots", false),
        line("broccoli", "Broccoli florets", false),
        line("onion", "Yellow onion", false),
        line("egg", "Large eggs", false),
        line("oil", "Olive oil", true),
        line("salt", "Salt", true),
        line("mystery", "Unobtainium", false),
        line("lemon", "Lemon", false),
    ];
    let steps = vec![
        step(
            1,
            Some("Sear the chicken"),
            "Sear the chicken until golden.",
            &["chicken"],
        ),
        step(
            2,
            Some("Boil the pasta"),
            "Boil the pasta until al dente.",
            &["pasta"],
        ),
        step(
            3,
            Some("Roast the vegetables"),
            "Heat the oven to 425°F. Toss the carrots and broccoli with the olive oil and salt, then roast.",
            &["carrot", "broccoli", "oil", "salt"],
        ),
        step(
            4,
            Some("Chop the onion"),
            "Finely chop the onion.",
            &["onion"],
        ),
        step(
            5,
            Some("Whisk the eggs"),
            "Whisk the eggs until smooth.",
            &["egg"],
        ),
        step(
            6,
            Some("Serve"),
            "Spoon onto plates and serve.",
            &["chicken", "pasta"],
        ),
        step(
            7,
            Some("Season to taste"),
            "Season with salt to taste.",
            &["salt"],
        ),
        step(8, None, "Enjoy!", &[]),
        // No verb in the title: the text's first one. A food the table doesn't know is never drawn as a jar.
        step(
            9,
            Some("Cook the pasta"),
            "Rinse the pasta, then simmer it, covered.",
            &["mystery", "pasta"],
        ),
        // The first verb in the title wins; "diced" describes the onion, it is not the action.
        step(
            10,
            Some("Chop and fry the onion"),
            "Fry the diced onion.",
            &["onion"],
        ),
        step(11, None, "Add the diced onion to the skillet.", &["onion"]),
        // Only unknown foods and no tool: nothing, never the generic jar.
        step(12, Some("Add the mystery"), "Add it.", &["mystery"]),
        // A plural is a thing, not the action: "lemon slices" are not "slice".
        step(13, None, "Lay the lemon slices on top.", &["lemon"]),
    ];
    recipe("r_steps", draft(ingredients, steps))
}

#[tokio::test]
async fn each_step_draws_its_tool_and_its_own_ingredients() {
    let (_dir, core) = core_with(&[the_ticket_recipe()]).await;
    let r = get(&core, "r_steps").await;
    let got: Vec<Option<StepPicture>> = r.draft.steps.iter().map(|s| s.picture.clone()).collect();
    let want = vec![
        tool("frying_pan", Some("fire"), &["chicken"]),
        tool("pot", None, &["pasta"]),
        // ticket #154: the olive oil and salt are Pantry items, so only the box vegetables show.
        tool("oven", None, &["carrot", "broccoli"]),
        tool("cutting_board", Some("knife"), &["onion"]),
        tool("whisk", None, &["egg"]),
        Some(StepPicture::Dish),
        Some(StepPicture::Ingredients {
            ingredients: vec!["spice".into()],
        }),
        None,
        tool("pot", None, &["pasta"]),
        tool("cutting_board", Some("knife"), &["onion"]),
        tool("frying_pan", None, &["onion"]),
        None,
        Some(StepPicture::Ingredients {
            ingredients: vec!["lemon".into()],
        }),
    ];
    for (k, (g, w)) in got.iter().zip(&want).enumerate() {
        assert_eq!(g, w, "step {}: {:?}", k + 1, r.draft.steps[k].title);
    }
    assert_eq!(got.len(), want.len());

    // The JSON the screens get: a tagged picture, absent on a step with none.
    let v = core
        .call("recipe.get", json!({ "id": "r_steps" }))
        .await
        .unwrap();
    assert_eq!(
        v["steps"][0]["picture"],
        json!({"kind": "tool", "tool": "frying_pan", "mark": "fire", "ingredients": ["chicken"]})
    );
    assert_eq!(v["steps"][5]["picture"], json!({"kind": "dish"}));
    assert!(v["steps"][7].get("picture").is_none());

    // The scaled Recipe the Recipe page shows carries the same pictures.
    let scaled = core
        .call("recipe.scale", json!({ "id": "r_steps", "people": 4 }))
        .await
        .unwrap();
    assert_eq!(scaled["steps"], v["steps"]);
}

/// Ticket #154: Pantry items (salt, pepper, oil) fill a Step picture only when the step has no other ingredient
/// with an icon, and the foods that used to draw as something else draw as themselves.
#[tokio::test]
async fn pantry_items_show_only_when_nothing_else_does_and_each_food_draws_itself() {
    let ingredients = vec![
        line("chicken", "Boneless skinless chicken breasts", false),
        line("oil", "Olive oil", true),
        line("salt", "Salt", true),
        line("pepper", "Black pepper", true),
        line("beans", "Green beans", false),
        line("vinegar", "Rice vinegar", false),
        line("cider", "Apple cider vinegar", false),
        line("sesame", "Toasted sesame oil", false),
        line("veg_oil", "Vegetable oil", true),
        line("apple", "Green apple", false),
        line("cauli", "Cauliflower", false),
        line("yogurt", "Greek yogurt", false),
        line("starch", "Cornstarch", false),
        line("scallion", "Scallions", false),
        line("mystery", "Unobtainium", false),
    ];
    let steps = vec![
        step(
            1,
            Some("Sear the chicken"),
            "Season the chicken with salt, then sear it in the oil.",
            &["chicken", "oil", "salt"],
        ),
        step(
            2,
            Some("Season"),
            "Season with salt and pepper.",
            &["salt", "pepper"],
        ),
        step(3, None, "Sprinkle with salt.", &["salt"]),
        step(
            4,
            Some("Blanch the green beans"),
            "Blanch the green beans, then toss with the oil.",
            &["beans", "oil"],
        ),
        step(
            5,
            Some("Make the dressing"),
            "Whisk the rice vinegar, cider vinegar and sesame oil.",
            &["vinegar", "cider", "sesame"],
        ),
        step(
            6,
            Some("Chop the apple"),
            "Chop the apple and the cauliflower.",
            &["apple", "cauli", "veg_oil"],
        ),
        // A box ingredient the table doesn't know draws nothing, so the Pantry oil still shows.
        step(
            7,
            Some("Heat the oil"),
            "Heat the oil.",
            &["mystery", "veg_oil"],
        ),
    ];
    let r = recipe("r_pantry", draft(ingredients, steps));
    let (_dir, core) = core_with(&[r]).await;
    let read = get(&core, "r_pantry").await;
    let got: Vec<Option<StepPicture>> =
        read.draft.steps.iter().map(|s| s.picture.clone()).collect();
    let only = |names: &[&str]| {
        Some(StepPicture::Ingredients {
            ingredients: names.iter().map(|s| s.to_string()).collect(),
        })
    };
    let want = vec![
        tool("frying_pan", Some("fire"), &["chicken"]),
        only(&["spice"]),
        only(&["spice"]),
        tool("pot", None, &["green_beans"]),
        tool("whisk", None, &["vinegar", "oil"]),
        tool(
            "cutting_board",
            Some("knife"),
            &["green_apple", "cauliflower"],
        ),
        only(&["oil"]),
    ];
    for (k, (g, w)) in got.iter().zip(&want).enumerate() {
        assert_eq!(g, w, "step {}: {:?}", k + 1, read.draft.steps[k].title);
    }
    assert_eq!(got.len(), want.len());

    // The ingredient rows the Recipe page shows carry the same icons.
    let v = core
        .call("recipe.get", json!({ "id": "r_pantry" }))
        .await
        .unwrap();
    for (id, want) in [
        ("oil", "oil"),
        ("veg_oil", "oil"),
        ("sesame", "oil"),
        ("vinegar", "vinegar"),
        ("cider", "vinegar"),
        ("beans", "green_beans"),
        ("apple", "green_apple"),
        ("cauli", "cauliflower"),
        ("yogurt", "yogurt"),
        ("starch", "flour"),
        ("scallion", "scallions"),
    ] {
        assert_eq!(v["ingredientIcons"][id], json!(want), "{id}");
    }
}

/// Ticket #158: zucchini, a red, yellow or orange pepper, ground meat and sugar each draw as themselves: on the
/// ingredient rows, on Step pictures and on the Recipe's Dish picture.
#[tokio::test]
async fn zucchini_coloured_peppers_ground_meat_and_sugar_draw_as_themselves() {
    let ingredients = vec![
        line("turkey", "Ground turkey", false),
        line("beef", "Ground beef", false),
        line("pork", "Ground pork", false),
        line("chicken", "Ground chicken", false),
        line("zucchini", "Zucchini", false),
        line("courgette", "Courgette", false),
        line("red", "Red bell pepper", false),
        line("yellow", "Yellow bell peppers", false),
        line("orange", "Orange bell pepper", false),
        line("green", "Green bell pepper", false),
        line("sugar", "Sugar", true),
        line("brown", "Brown sugar", false),
        line("powdered", "Powdered sugar", false),
        line("flakes", "Red pepper flakes", true),
        line("salt", "Salt", true),
    ];
    let steps = vec![
        step(
            1,
            Some("Sear the meat"),
            "Sear the ground turkey and ground beef with a pinch of salt.",
            &["turkey", "beef", "salt"],
        ),
        step(
            2,
            Some("Chop the vegetables"),
            "Chop the zucchini and the peppers.",
            &["zucchini", "red", "yellow", "orange"],
        ),
        step(
            3,
            Some("Make the glaze"),
            "Whisk the sugar, brown sugar and powdered sugar.",
            &["sugar", "brown", "powdered"],
        ),
    ];
    let mut d = draft(ingredients, steps);
    // The title says only "Turkey": the ground turkey in the ingredients makes it the mince, not a poultry leg.
    d.title = "Turkey & Zucchini Skillet".into();
    // The subtitle names the turkey again: still the mince alone, no poultry leg beside it.
    d.subtitle = "with Red Peppers, Seasoned Turkey & a Brown Sugar Glaze".into();
    d.main_protein = "turkey".into();
    let (_dir, core) = core_with(&[recipe("r_158", d)]).await;

    let v = core
        .call("recipe.get", json!({ "id": "r_158" }))
        .await
        .unwrap();
    for (id, want) in [
        ("turkey", "ground_meat"),
        ("beef", "ground_meat"),
        ("pork", "ground_meat"),
        ("chicken", "ground_meat"),
        ("zucchini", "zucchini"),
        ("courgette", "zucchini"),
        ("red", "red_bell_pepper"),
        ("yellow", "yellow_bell_pepper"),
        ("orange", "orange_bell_pepper"),
        ("green", "bell_pepper"),
        ("sugar", "sugar"),
        ("brown", "sugar"),
        ("powdered", "sugar"),
        ("flakes", "spice"),
        ("salt", "spice"),
    ] {
        assert_eq!(v["ingredientIcons"][id], json!(want), "{id}");
    }

    let read: Recipe = serde_json::from_value(v).unwrap();
    let got: Vec<Option<StepPicture>> =
        read.draft.steps.iter().map(|s| s.picture.clone()).collect();
    assert_eq!(
        got,
        vec![
            tool("frying_pan", Some("fire"), &["ground_meat"]),
            tool(
                "cutting_board",
                Some("knife"),
                &["zucchini", "red_bell_pepper", "yellow_bell_pepper"],
            ),
            tool("whisk", None, &["sugar"]),
        ]
    );

    // The Dish picture shows the mince, the zucchini and the red pepper, never a poultry leg, a cucumber or sugar.
    let icons = &read.picture.icons;
    for want in ["ground_meat", "zucchini", "red_bell_pepper"] {
        assert!(icons.iter().any(|i| i == want), "{want} in {icons:?}");
    }
    for never in ["chicken", "cucumber", "bell_pepper", "sugar", "spice"] {
        assert!(!icons.iter().any(|i| i == never), "{never} in {icons:?}");
    }
}

/// Ticket #164: yellow and summer squash draw as a squash, not a sweet potato, and so do butternut and pumpkin: on
/// the ingredient rows, on Step pictures and on the Recipe's Dish picture when its title names them.
#[tokio::test]
async fn yellow_and_summer_squash_butternut_and_pumpkin_draw_as_themselves() {
    let ingredients = vec![
        line("yellow", "Yellow squash", false),
        line("summer", "Summer squash", false),
        line("both", "Yellow summer squash", false),
        line("butternut", "Butternut squash", false),
        line("pumpkin", "Pumpkin puree", false),
        line("acorn", "Acorn squash", false),
        line("zucchini", "Zucchini squash", false),
        line("sweet", "Sweet potato", false),
        line("oil", "Olive oil", true),
    ];
    let steps = vec![
        step(
            1,
            Some("Chop the vegetables"),
            "Chop the yellow squash, summer squash and sweet potato.",
            &["yellow", "summer", "both", "sweet"],
        ),
        step(
            2,
            Some("Sear the squash"),
            "Sear the butternut squash and the pumpkin puree in a drizzle of oil.",
            &["butternut", "pumpkin", "oil"],
        ),
    ];
    let mut d = draft(ingredients, steps);
    d.title = "Yellow Squash & Butternut Gratin".into();
    d.subtitle = "with Pumpkin Cream".into();
    d.main_protein = "veggie".into();
    let (_dir, core) = core_with(&[recipe("r_164", d)]).await;

    let v = core
        .call("recipe.get", json!({ "id": "r_164" }))
        .await
        .unwrap();
    for (id, want) in [
        ("yellow", "yellow_squash"),
        ("summer", "yellow_squash"),
        ("both", "yellow_squash"),
        ("butternut", "butternut_squash"),
        ("pumpkin", "pumpkin"),
        ("acorn", "butternut_squash"),
        ("zucchini", "zucchini"),
        ("sweet", "sweet_potato"),
    ] {
        assert_eq!(v["ingredientIcons"][id], json!(want), "{id}");
    }

    let read: Recipe = serde_json::from_value(v).unwrap();
    let got: Vec<Option<StepPicture>> =
        read.draft.steps.iter().map(|s| s.picture.clone()).collect();
    assert_eq!(
        got,
        vec![
            tool(
                "cutting_board",
                Some("knife"),
                &["yellow_squash", "sweet_potato"],
            ),
            tool("frying_pan", Some("fire"), &["butternut_squash", "pumpkin"]),
        ]
    );

    // The Dish picture shows the yellow squash, the butternut and the pumpkin, never a sweet potato.
    let icons = &read.picture.icons;
    for want in ["yellow_squash", "butternut_squash", "pumpkin"] {
        assert!(icons.iter().any(|i| i == want), "{want} in {icons:?}");
    }
    assert!(
        !icons.iter().any(|i| i == "sweet_potato"),
        "sweet_potato in {icons:?}"
    );
}

#[tokio::test]
async fn the_same_recipe_always_draws_the_same_step_pictures() {
    let r = the_ticket_recipe();
    let mut other = r.clone();
    other.id = "r_steps_again".into();
    let (_dir, core) = core_with(&[r, other]).await;
    let a = get(&core, "r_steps").await;
    let b = get(&core, "r_steps").await;
    let c = get(&core, "r_steps_again").await;
    let pictures = |r: &Recipe| -> Vec<Option<StepPicture>> {
        r.draft.steps.iter().map(|s| s.picture.clone()).collect()
    };
    assert_eq!(pictures(&a), pictures(&b));
    assert_eq!(pictures(&a), pictures(&c));
    assert!(pictures(&a).iter().any(Option::is_some));
}

#[tokio::test]
async fn a_recipe_stored_without_step_pictures_gets_them() {
    let r = the_ticket_recipe();
    // Saved as a Recipe from before ticket #148: no step carries the field.
    let stored = serde_json::to_value(&r).unwrap();
    for s in stored["steps"].as_array().unwrap() {
        assert!(s.get("picture").is_none(), "{s}");
    }
    let (_dir, core) = core_with(&[r]).await;
    let read = get(&core, "r_steps").await;
    assert_eq!(
        read.draft.steps[0].picture,
        tool("frying_pan", Some("fire"), &["chicken"])
    );
    // A stored picture never counts: the core works it out again on each read.
    let mut stale = the_ticket_recipe();
    stale.id = "r_stale".into();
    stale.draft.steps[0].picture = Some(StepPicture::Dish);
    core.store()
        .await
        .unwrap()
        .save_recipe(&stale)
        .await
        .unwrap();
    let read = get(&core, "r_stale").await;
    assert_eq!(
        read.draft.steps[0].picture,
        tool("frying_pan", Some("fire"), &["chicken"])
    );
}

#[tokio::test]
async fn most_demo_recipe_steps_have_a_picture_and_every_icon_is_bundled() {
    let recipes: Vec<Recipe> = demo::recipes()
        .iter()
        .enumerate()
        .map(|(k, d)| recipe(&format!("r_demo_{k}"), d.clone()))
        .collect();
    let (_dir, core) = core_with(&recipes).await;
    let (mut steps, mut drawn) = (0usize, 0usize);
    let mut missing = Vec::new();
    for r in &recipes {
        let read = get(&core, &r.id).await;
        for s in &read.draft.steps {
            steps += 1;
            if std::env::var_os("PRINT_STEP_PICTURES").is_some() {
                println!(
                    "STEP\t{}\t{:?}\t{}",
                    read.draft.title,
                    s.title,
                    serde_json::to_string(&s.picture).unwrap()
                );
            }
            let names: Vec<&str> = match &s.picture {
                None => {
                    missing.push(format!("{}: {:?}", read.draft.title, s.title));
                    continue;
                }
                Some(StepPicture::Dish) => vec![],
                Some(StepPicture::Ingredients { ingredients }) => {
                    assert!(!ingredients.is_empty());
                    ingredients.iter().map(String::as_str).collect()
                }
                Some(StepPicture::Tool {
                    tool,
                    mark,
                    ingredients,
                }) => std::iter::once(tool.as_str())
                    .chain(mark.as_deref())
                    .chain(ingredients.iter().map(String::as_str))
                    .collect(),
            };
            drawn += 1;
            for name in names {
                assert_ne!(name, GENERIC, "{}: never the generic jar", read.draft.title);
                assert!(pictures::by_name(name).is_some(), "{name} is bundled");
            }
            if let Some(
                StepPicture::Tool { ingredients, .. } | StepPicture::Ingredients { ingredients },
            ) = &s.picture
            {
                assert!(ingredients.len() <= pictures::MAX_STEP_INGREDIENTS);
            }
        }
    }
    println!("demo steps with a picture: {drawn} of {steps}; without: {missing:#?}");
    assert!(
        drawn * 100 >= steps * 80,
        "{drawn} of {steps} demo steps have a picture"
    );
}

#[test]
fn every_action_draws_a_bundled_tool() {
    for (phrase, action) in ACTIONS {
        if let Action::Tool(tool, mark) = action {
            for name in std::iter::once(tool).chain(mark.iter()) {
                let icon = pictures::by_name(name).unwrap_or_else(|| panic!("{phrase}: {name}"));
                // A food icon only for the shallow pan, Noto's shallow pan of food.
                assert!(
                    icon.role == pictures::Role::Tool || *name == "stir_fry",
                    "{phrase}: {name}"
                );
            }
        }
    }
    // The tools never appear on a Dish picture: no ingredient or dish word names one.
    for i in ICONS.iter().filter(|i| i.role == pictures::Role::Tool) {
        assert!(
            !pictures::TABLE.iter().any(|(_, name)| *name == i.name),
            "{} is a tool",
            i.name
        );
    }
}

#[test]
fn the_agent_is_never_asked_for_step_pictures_and_the_screens_contract_has_them() {
    let step_props = |s: &Value| -> Vec<String> {
        s["$defs"]["Step"]["properties"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect()
    };
    for s in [
        hellofork_core::schema::agent_output("RecipeDraft").unwrap(),
        serde_json::to_value(schemars::schema_for!(RecipeDraft)).unwrap(),
    ] {
        let props = step_props(&s);
        assert!(props.contains(&"ingredientIds".to_string()));
        assert!(!props.contains(&"picture".to_string()), "{props:?}");
    }
    let contract = hellofork_core::schema::contract();
    for name in ["Recipe", "ScaledRecipe"] {
        assert!(
            step_props(&contract[name]).contains(&"picture".to_string()),
            "{name}"
        );
        assert!(contract[name]["$defs"]["StepPicture"].is_object(), "{name}");
    }
    assert!(!step_props(&contract["RecipeDraft"]).contains(&"picture".to_string()));
    assert!(contract["StepPicture"].is_object());
}

/// Words that say little alone look ahead for the tool; tool nouns read in the plural; "to serve" and the like are
/// not the serving step; a few phrases that are not actions (review of ticket #148).
#[test]
fn vague_verbs_plurals_and_phrases_that_are_not_actions() {
    let pan = Action::Tool("frying_pan", None);
    let sear = Action::Tool("frying_pan", Some("fire"));
    let pot = Action::Tool("pot", None);
    let oven = Action::Tool("oven", None);
    let grill = Action::Tool("grill", None);
    let bowl = Action::Tool("bowl", None);
    for (text, want) in [
        ("Preheat a large skillet over medium-high heat.", Some(pan)),
        ("Preheat the grill to high.", Some(grill)),
        ("Preheat the oven to 425°F.", Some(oven)),
        ("Preheat to 425°F, then toss the potatoes.", Some(oven)),
        (
            "Heat a drizzle of oil in a large pan over medium heat.",
            Some(pan),
        ),
        ("Cook the orzo in a large pot of salted water.", Some(pot)),
        ("Line two baking sheets with foil.", Some(oven)),
        ("Divide between 2 bowls.", Some(bowl)),
        ("Cook the rice and keep warm until ready to serve.", None),
        ("Reserve some cilantro for garnish.", None),
        ("Cook until crisp-tender, 4 minutes.", None),
        ("Place the squash cut side down on a sheet pan.", Some(oven)),
        ("Pan-sear the scallops.", Some(sear)),
        ("Pour into a loaf pan.", Some(oven)),
    ] {
        let s = step(1, None, text, &[]);
        assert_eq!(pictures::step_action(&s), want, "{text}");
    }
}
