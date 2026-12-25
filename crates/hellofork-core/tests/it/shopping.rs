//! Golden tests ported from the earlier shopping tool `tests/test_shopping_list.py` and `tests/test_search_terms.py`
//! (English and US units; the French cases are dropped with the French rules). The cases that used
//! the earlier shopping tool's Food.com fixture Catalogue (not shipped) use small Recipes written here in their shape.

use hellofork_core::recipes::{scale_recipe, scale_step_text};
use hellofork_core::shopping::amount_label;
use hellofork_core::shopping::{
    BoxMarks, DEFAULT_STAPLES, Dimension, build_box, canonical_unit, clean_name, fold_accents,
    is_staple, normalise_name, parse_amount, parse_ingredient_line, parse_quantity, parse_size,
    product_name, search_terms, to_measure,
};
use hellofork_core::types::*;

// --- Helpers --------------------------------------------------------------------------------------------------

fn ing(name: &str, amount: Option<f64>, unit: Unit) -> Ingredient {
    Ingredient {
        id: String::new(),
        name: name.into(),
        amount,
        unit,
        pantry: false,
        note: None,
        contains: vec![],
    }
}

/// An ingredient from a recipe page line ("2 tablespoons unsalted butter, softened"), in contract units.
fn line_ing(text: &str) -> Ingredient {
    let (amount, unit, name) = parse_ingredient_line(text);
    let unit = match unit.as_deref() {
        None => Unit::Count,
        Some("g") => Unit::G,
        Some("oz") => Unit::Oz,
        Some("lb") => Unit::Lb,
        Some("ml") => Unit::Ml,
        Some("fl oz") => Unit::FlOz,
        Some("cup") => Unit::Cup,
        Some("tbsp") => Unit::Tbsp,
        Some("tsp") => Unit::Tsp,
        Some("clove") => Unit::Clove,
        Some("can") => Unit::Can,
        Some("pinch") => Unit::Pinch,
        Some(other) => panic!("no contract unit for {other} in {text:?}"),
    };
    ing(&name, amount, unit)
}

fn recipe(id: &str, servings: u8, ingredients: Vec<Ingredient>) -> Recipe {
    Recipe {
        id: id.into(),
        draft: RecipeDraft {
            title: id.into(),
            subtitle: String::new(),
            description: String::new(),
            total_minutes: 30,
            prep_minutes: 10,
            difficulty: Difficulty::Easy,
            tags: vec![],
            preferences: vec![],
            main_protein: String::new(),
            allergens: vec![],
            utensils: vec![],
            base_servings: servings,
            ingredients,
            nutrition: Nutrition {
                energy_kcal: 0.0,
                fat_g: 0.0,
                saturated_fat_g: 0.0,
                carbohydrate_g: 0.0,
                sugar_g: 0.0,
                dietary_fiber_g: 0.0,
                protein_g: 0.0,
                cholesterol_mg: 0.0,
                sodium_mg: 0.0,
            },
            nutrition_sources: Default::default(),
            agent_nutrition: None,
            salt_assumed: false,
            steps: vec![],
        },
        picture: DishPicture::default(),
        ingredient_icons: Default::default(),
        warnings: vec![],
        origin: Origin::Agent {
            agent: AgentKind::Claude,
        },
        created_at: "2026-11-30T00:00:00Z".into(),
    }
}

fn boxed(people: u8, recipes: &[Recipe]) -> WeekBox {
    build_box(
        "2026-W49".into(),
        people,
        recipes,
        &[],
        &BoxMarks::default(),
    )
}

/// The Order lines (not Pantry items) as (name, amount, unit).
fn order_lines(b: &WeekBox) -> Vec<(String, Option<f64>, Unit)> {
    b.lines
        .iter()
        .filter(|l| !l.pantry)
        .map(|l| (l.name.clone(), l.amount, l.unit))
        .collect()
}

fn pantry_names(b: &WeekBox) -> Vec<String> {
    let mut names: Vec<String> = b
        .lines
        .iter()
        .filter(|l| l.pantry)
        .map(|l| l.name.to_lowercase().replace('-', " "))
        .collect();
    names.sort();
    names
}

fn line<'a>(b: &'a WeekBox, name: &str) -> &'a BoxLine {
    let found: Vec<_> = b.lines.iter().filter(|l| l.name == name).collect();
    assert_eq!(found.len(), 1, "one {name:?} line in {:#?}", b.lines);
    found[0]
}

// --- Combining the week ----------------------------------------------------------------------------------------

#[test]
fn the_same_ingredient_across_recipes_becomes_one_line() {
    let b = boxed(
        2,
        &[
            recipe(
                "a",
                2,
                vec![
                    ing("boneless skinless chicken breast", Some(1.0), Unit::Lb),
                    ing("eggs", Some(3.0), Unit::Count),
                ],
            ),
            recipe(
                "b",
                2,
                vec![
                    ing("chicken breasts", Some(1.0), Unit::Lb),
                    ing("egg", Some(4.0), Unit::Count),
                ],
            ),
        ],
    );
    let chicken = line(&b, "Boneless skinless chicken breast"); // named as first written
    assert_eq!((chicken.amount, chicken.unit), (Some(2.0), Unit::Lb));
    assert_eq!(chicken.search_phrase, "chicken breast");
    assert_eq!(chicken.recipe_ids, vec!["a", "b"]);
    let eggs = line(&b, "Eggs"); // "eggs" in one Recipe, "egg" in another; named as first written
    assert_eq!((eggs.amount, eggs.unit), (Some(7.0), Unit::Count));
    assert_eq!(b.lines.len(), 2);
}

#[test]
fn compatible_units_are_converted_before_combining() {
    let b = boxed(
        2,
        &[
            recipe(
                "a",
                2,
                vec![
                    ing("chicken breast", Some(1.0), Unit::Lb),
                    ing("Greek yogurt", Some(0.5), Unit::Cup),
                ],
            ),
            recipe(
                "b",
                2,
                vec![
                    ing("Boneless Skinless Chicken Breasts", Some(8.0), Unit::Oz),
                    ing("greek yogurt", Some(4.0), Unit::Tbsp),
                ],
            ),
        ],
    );
    // 1 lb + 8 oz, shown in the largest unit used; 1/2 cup + 4 tbsp
    assert_eq!(
        order_lines(&b),
        vec![
            ("Chicken breast".into(), Some(1.5), Unit::Lb),
            ("Greek yogurt".into(), Some(0.75), Unit::Cup),
        ]
    );
}

#[test]
fn mass_and_volume_are_never_converted_into_each_other() {
    let b = boxed(
        2,
        &[
            recipe("a", 2, vec![ing("cheddar cheese", Some(0.5), Unit::Cup)]),
            recipe("b", 2, vec![ing("cheddar cheese", Some(4.0), Unit::Oz)]),
        ],
    );
    assert_eq!(
        order_lines(&b),
        vec![
            ("Cheddar cheese".into(), Some(0.5), Unit::Cup),
            ("Cheddar cheese".into(), Some(4.0), Unit::Oz),
        ]
    );
    assert_ne!(b.lines[0].id, b.lines[1].id);
}

#[test]
fn different_count_units_stay_apart() {
    let b = boxed(
        2,
        &[
            recipe("a", 2, vec![ing("garlic", Some(3.0), Unit::Clove)]),
            recipe("b", 2, vec![ing("garlic", Some(1.0), Unit::Count)]),
            recipe("c", 2, vec![ing("garlic", Some(2.0), Unit::Clove)]),
        ],
    );
    assert_eq!(
        order_lines(&b),
        vec![
            ("Garlic".into(), Some(5.0), Unit::Clove),
            ("Garlic".into(), Some(1.0), Unit::Count),
        ]
    );
}

#[test]
fn each_recipe_is_scaled_from_its_servings_to_the_people() {
    let b = boxed(
        3,
        &[
            recipe("roast", 6, vec![ing("chuck roast", Some(3.0), Unit::Lb)]),
            recipe(
                "chicken",
                2,
                vec![ing("chicken breast", Some(1.0), Unit::Lb)],
            ),
        ],
    );
    assert_eq!(
        order_lines(&b),
        vec![
            ("Chuck roast".into(), Some(1.5), Unit::Lb),
            ("Chicken breast".into(), Some(1.5), Unit::Lb),
        ]
    );
    assert_eq!(b.people, 3);
}

// --- One unit ladder (ticket 17, B2 / HK-32) -------------------------------------------------------------------

#[test]
fn the_same_amount_reads_the_same_on_the_recipe_page_in_cook_steps_and_in_the_box() {
    let r = recipe(
        "r",
        2,
        vec![
            ing("chicken thighs", Some(10.0), Unit::Oz),
            ing("honey", Some(3.0), Unit::Tbsp),
            ing("cornstarch", Some(1.0), Unit::Tsp),
            ing("jasmine rice", Some(0.75), Unit::Cup),
            ing("chicken stock", Some(4.0), Unit::FlOz),
            ing("ground beef", Some(0.5), Unit::Lb),
            ing("tofu", Some(250.0), Unit::G),
            ing("limes", Some(1.0), Unit::Count),
        ],
    );
    for people in [2u8, 3, 4, 6] {
        let page = scale_recipe(&r, people).recipe.draft.ingredients;
        let b = boxed(people, std::slice::from_ref(&r));
        assert_eq!(b.lines.len(), page.len());
        for (ing, line) in page.iter().zip(&b.lines) {
            assert_eq!(
                (ing.amount, ing.unit),
                (line.amount, line.unit),
                "{} for {people}",
                ing.name
            );
            let base = r
                .draft
                .ingredients
                .iter()
                .find(|i| i.name == ing.name)
                .unwrap();
            let written = format!(
                "Add {} {}.",
                base.amount.unwrap(),
                amount_label(1.0, base.unit).trim_start_matches("1 ")
            );
            if base.unit != Unit::Count {
                let factor = f64::from(people) / 2.0;
                assert_eq!(
                    scale_step_text(&written, factor),
                    format!("Add {}.", amount_label(ing.amount.unwrap(), ing.unit)),
                    "{} for {people}",
                    ing.name
                );
            }
        }
    }
    // The 4-serving 20 oz reads 1¼ lb everywhere, never "20 oz".
    let b = boxed(4, std::slice::from_ref(&r));
    assert_eq!((b.lines[0].amount, b.lines[0].unit), (Some(1.25), Unit::Lb));
}

#[test]
fn a_merged_amount_never_steps_back_down_the_ladder() {
    let recipes = [
        recipe("a", 2, vec![ing("chicken breast", Some(10.0), Unit::Oz)]),
        recipe("b", 4, vec![ing("chicken breasts", Some(4.0), Unit::Oz)]),
    ];
    let shown: Vec<(Option<f64>, Unit)> = [2u8, 3, 4, 6]
        .iter()
        .map(|p| {
            let b = boxed(*p, &recipes);
            (b.lines[0].amount, b.lines[0].unit)
        })
        .collect();
    assert_eq!(
        shown,
        vec![
            (Some(12.0), Unit::Oz),
            (Some(1.25), Unit::Lb), // 18 oz
            (Some(1.5), Unit::Lb),
            (Some(2.25), Unit::Lb),
        ]
    );
}

#[test]
fn neutral_cooking_oils_are_one_line_in_cups_from_four_tablespoons() {
    let b = boxed(
        4,
        &[
            recipe("a", 3, vec![ing("Cooking oil", Some(1.0), Unit::Tbsp)]),
            recipe("b", 2, vec![ing("Vegetable oil", Some(3.0), Unit::Tbsp)]),
        ],
    );
    let oils: Vec<_> = b.lines.iter().filter(|l| l.name.ends_with("oil")).collect();
    assert_eq!(oils.len(), 1, "{:#?}", b.lines);
    // 1⅓ + 6 = 7⅓ tbsp: ½ cup, never "7⅓ tbsp".
    assert_eq!(
        (oils[0].name.as_str(), oils[0].amount, oils[0].unit),
        ("Cooking oil", Some(0.5), Unit::Cup)
    );
    assert!(oils[0].pantry);
    assert_eq!(oils[0].recipe_ids, vec!["a", "b"]);
    // Olive oil has a taste of its own: its own line.
    let b = boxed(
        2,
        &[
            recipe("a", 2, vec![ing("olive oil", Some(1.0), Unit::Tbsp)]),
            recipe("b", 2, vec![ing("vegetable oil", Some(1.0), Unit::Tbsp)]),
        ],
    );
    assert_eq!(b.lines.len(), 2);
}

// --- Staples (Pantry items) ------------------------------------------------------------------------------------

#[test]
fn staple_spellings_are_recognised() {
    let b = boxed(
        2,
        &[recipe(
            "a",
            2,
            vec![
                ing("Kosher Salt", Some(1.0), Unit::Tsp),
                ing("freshly ground black pepper", None, Unit::ToTaste),
                ing("Extra-Virgin Olive Oil", Some(2.0), Unit::Tbsp),
                ing("all-purpose flour", Some(1.0), Unit::Cup),
                ing("ground cumin", Some(1.0), Unit::Tsp),
                ing("bell peppers", Some(2.0), Unit::Count),
            ],
        )],
    );
    assert_eq!(
        order_lines(&b),
        vec![("Bell peppers".into(), Some(2.0), Unit::Count)]
    );
    assert_eq!(pantry_names(&b).len(), 5);
}

#[test]
fn pantry_staples_from_settings_are_pantry_items_too() {
    let b = build_box(
        "2026-W49".into(),
        2,
        &[recipe(
            "a",
            2,
            vec![
                ing("Soy Sauce", Some(2.0), Unit::Tbsp),
                ing("eggs", Some(2.0), Unit::Count),
                ing("honey", Some(1.0), Unit::Tbsp),
            ],
        )],
        &["soy sauce".into(), "Egg".into()],
        &BoxMarks::default(),
    );
    assert_eq!(pantry_names(&b), vec!["eggs", "soy sauce"]);
    assert_eq!(
        order_lines(&b),
        vec![("Honey".into(), Some(1.0), Unit::Tbsp)]
    );
}

#[test]
fn the_agents_pantry_flag_makes_a_pantry_item() {
    let mut honey = ing("Honey", Some(2.0), Unit::Tbsp);
    honey.pantry = true;
    let b = boxed(2, &[recipe("a", 2, vec![honey])]);
    assert!(b.lines[0].pantry);
    assert!(!b.lines[0].pantry_set_by_you);
}

#[test]
fn default_staples() {
    for name in [
        "salt",
        "Sea salt",
        "pepper",
        "black pepper",
        "water",
        "cold water",
        "oil",
        "vegetable oil",
        "olive oil",
        "canola oil",
        "butter",
        "unsalted butter",
        "sugar",
        "granulated sugar",
        "flour",
        "Seasoned flour",
        "garlic powder",
        "onion powder",
        "paprika",
        "cumin",
        "chili powder",
        "oregano",
        "dried basil",
        "cinnamon",
        "baking soda",
        "baking powder",
        "vanilla extract",
        "salt and pepper to taste",
        "bay leaves",
        "red pepper flakes",
    ] {
        assert!(is_staple(name, &[]), "{name}");
    }
}

#[test]
fn ingredients_that_are_not_staples() {
    for name in [
        "bell pepper",
        "red bell peppers",
        "jalapeno pepper",
        "garlic",
        "fresh basil",
        "fresh oregano",
        "sesame oil",
        "peanut butter",
        "brown rice",
        "ground beef",
        "fresh ginger",
        "chicken broth",
        "soy sauce",
        "seasoned breadcrumbs",
        "seasoned rice vinegar",
    ] {
        assert!(!is_staple(name, &[]), "{name}");
    }
}

#[test]
fn default_staples_are_stored_normalised() {
    for s in DEFAULT_STAPLES.iter() {
        assert_eq!(&normalise_name(s), s);
    }
}

#[test]
fn staples_behind_words_that_only_describe_them() {
    for name in [
        "Cold butter",
        "cold unsalted butter, cubed",
        "very cold butter",
        "melted butter",
        "softened butter",
        "butter, softened",
        "room temperature butter",
        "butter for greasing",
        "virgin olive oil",
        "mild olive oil",
        "pure olive oil",
        "good-quality extra-virgin olive oil",
        "olive oil, for drizzling",
        "neutral oil",
        "oil for frying",
        "vegetable oil for deep frying",
        "non-stick cooking spray",
        "olive oil cooking spray",
        "butter-flavored cooking spray",
        "olive oil spray",
        "fine sea salt",
        "coarse kosher salt",
        "flaky sea salt",
        "iodized salt",
        "coarsely ground black pepper",
        "fresh cracked black pepper",
        "ground white pepper",
        "whole black peppercorns",
        "salt and freshly ground black pepper",
        "Kosher Salt & Freshly Ground Pepper",
        "sea salt and cracked black pepper",
        "white granulated sugar",
        "unbleached all-purpose flour",
        "sifted all-purpose flour",
        "flour, for dusting",
        "freshly grated nutmeg",
        "ground mustard",
        "ground red pepper",
        "mild chili powder",
        "filtered water",
        "very hot water",
    ] {
        assert!(is_staple(name, &[]), "{name}");
    }
}

#[test]
fn words_that_make_another_product_keep_it_on_the_order() {
    for name in [
        "brown sugar",
        "light brown sugar",
        "powdered sugar",
        "sesame oil",
        "toasted sesame oil",
        "virgin coconut oil",
        "peanut butter",
        "sweet pepper",
        "hot pepper",
        "green pepper",
        "red pepper",
        "fresh oregano",
        "whole wheat flour",
        "self-rising flour",
        "bread flour",
        "whole milk",
        "cold milk",
        "white rice",
        "white wine vinegar",
        "softened cream cheese",
        "salted peanuts",
        "sea scallops",
        "smoked salt",
        "light corn syrup",
        "salt and vinegar chips",
        "half-and-half",
    ] {
        assert!(!is_staple(name, &[]), "{name}");
    }
}

#[test]
fn page_lines_of_staples_behind_descriptions_buy_nothing() {
    let lines = [
        "2 tablespoons unsalted butter, softened",
        "1 1/3 tablespoons cold butter",
        "a knob of butter",
        "a little olive oil",
        "2 tablespoons extra-virgin olive oil",
        "vegetable oil, for frying",
        "nonstick cooking spray",
        "1 teaspoon kosher salt",
        "1/2 teaspoon fine sea salt",
        "salt and freshly ground black pepper, to taste",
        "1/4 teaspoon coarsely ground black pepper",
        "1 cup unbleached all-purpose flour",
        "a splash of water",
        "1/4 teaspoon freshly grated nutmeg",
    ];
    let b = boxed(
        2,
        &[recipe(
            "pantry",
            2,
            lines.iter().map(|l| line_ing(l)).collect(),
        )],
    );
    assert_eq!(order_lines(&b), vec![]);
    // Spellings on the Staples list are shown as written; others by the Staple they describe.
    let mut names = pantry_names(&b);
    names.dedup();
    assert_eq!(
        names,
        vec![
            "black pepper",
            "butter",
            "extra virgin olive oil",
            "flour",
            "kosher salt",
            "nonstick cooking spray",
            "nutmeg",
            "olive oil",
            "salt",
            "salt and black pepper",
            "unsalted butter",
            "vegetable oil",
        ]
    );
}

#[test]
fn each_staple_is_one_line_named_by_the_staple_an_option_names() {
    let b = boxed(
        2,
        &[
            recipe(
                "a",
                2,
                vec![
                    ing("butter", Some(1.0), Unit::Tbsp),
                    ing("salt", Some(1.0), Unit::Tsp),
                    ing("chicken broth or water", Some(1.0), Unit::Cup),
                ],
            ),
            recipe(
                "b",
                2,
                vec![
                    ing("cold butter, cubed", Some(2.0), Unit::Tbsp),
                    ing("fine sea salt", Some(1.0), Unit::Tsp),
                    ing("water", Some(2.0), Unit::Cup),
                    ing("Unsalted butter", Some(1.0), Unit::Tbsp),
                ],
            ),
        ],
    );
    assert_eq!(order_lines(&b), vec![]);
    // "cold butter" merges with "butter"; "chicken broth or water" is water (the person uses their own), and
    // water gets no line at all (ticket #114).
    assert_eq!(pantry_names(&b), vec!["butter", "salt", "unsalted butter"]);
    assert_eq!(line(&b, "Butter").amount, Some(3.0));
}

#[test]
fn water_is_never_a_line_of_the_box_in_any_spelling() {
    let b = boxed(
        2,
        &[recipe(
            "w",
            2,
            vec![
                ing("water", Some(2.0), Unit::Cup),
                ing("boiling water", Some(4.0), Unit::Cup),
                ing("very hot water", Some(1.0), Unit::Cup),
                ing("Cold water", None, Unit::ToTaste),
                ing("chicken broth or water", Some(1.0), Unit::Cup),
                ing("water or chicken broth", Some(1.0), Unit::Cup),
                ing("sparkling water", Some(1.0), Unit::Cup),
                ing("water chestnuts", Some(1.0), Unit::Can),
                ing("salt", Some(1.0), Unit::Tsp),
            ],
        )],
    );
    let names: Vec<String> = b.lines.iter().map(|l| l.name.to_lowercase()).collect();
    assert_eq!(names, vec!["sparkling water", "water chestnuts", "salt"]);
    assert_eq!(pantry_names(&b), vec!["salt"]);
}

// --- No amount (to taste) --------------------------------------------------------------------------------------

#[test]
fn uses_without_an_amount_are_kept() {
    let b = boxed(
        2,
        &[
            recipe("a", 2, vec![ing("avocado", None, Unit::ToTaste)]),
            recipe(
                "b",
                2,
                vec![
                    ing("cilantro", None, Unit::ToTaste),
                    ing("lime", Some(1.0), Unit::Count),
                ],
            ),
            recipe("c", 2, vec![ing("limes", None, Unit::ToTaste)]),
        ],
    );
    let avocado = line(&b, "Avocado");
    assert_eq!(
        (avocado.amount, avocado.unit, avocado.recipe_ids.clone()),
        (None, Unit::ToTaste, vec!["a".to_string()])
    );
    assert_eq!(line(&b, "Cilantro").amount, None);
    // A trailing note never names a line.
    let noted = boxed(
        2,
        &[recipe(
            "d",
            2,
            vec![
                ing("Salt to taste", None, Unit::ToTaste),
                ing("Parsley for garnish", None, Unit::ToTaste),
            ],
        )],
    );
    assert_eq!(
        noted
            .lines
            .iter()
            .map(|l| l.name.as_str())
            .collect::<Vec<_>>(),
        vec!["Salt", "Parsley"]
    );
    let lime = line(&b, "Lime"); // "limes" joins it; the known amount is a lower bound
    assert_eq!(
        (lime.amount, lime.recipe_ids.clone()),
        (Some(1.0), vec!["b".to_string(), "c".to_string()])
    );
}

// --- Quantities and units --------------------------------------------------------------------------------------

#[test]
fn parse_quantity_reads_us_amounts() {
    let cases: &[(&str, Option<f64>)] = &[
        ("2", Some(2.0)),
        ("0.5", Some(0.5)),
        (".5", Some(0.5)),
        ("1/2", Some(0.5)),
        ("1 1/2", Some(1.5)),
        ("1-1/2", Some(1.5)),
        ("½", Some(0.5)),
        ("1½", Some(1.5)),
        ("1 ½", Some(1.5)),
        ("¾", Some(0.75)),
        ("2-3", Some(3.0)),
        ("2 - 3", Some(3.0)),
        ("2–3", Some(3.0)),
        ("2 to 3", Some(3.0)),
        ("1/2-1", Some(1.0)),
        ("a", Some(1.0)),
        ("one", Some(1.0)),
        ("Two", Some(2.0)),
        ("a dozen", Some(12.0)),
        ("", None),
        ("some", None),
        ("to taste", None),
        ("1/0", None),
        ("0", None),
        ("2 cups", None),
    ];
    for (text, expected) in cases {
        assert_eq!(parse_quantity(text), *expected, "{text:?}");
    }
}

#[test]
fn parse_amount_reads_the_unit_too() {
    type Amount<'a> = (Option<f64>, Option<&'a str>);
    let cases: &[(&str, Amount)] = &[
        ("1 1/2 cups", (Some(1.5), Some("cup"))),
        ("3 Tbsp.", (Some(3.0), Some("tbsp"))),
        ("1 T", (Some(1.0), Some("tbsp"))),
        ("2 t", (Some(2.0), Some("tsp"))),
        ("16 oz", (Some(16.0), Some("oz"))),
        ("64 fl. oz", (Some(64.0), Some("fl oz"))),
        ("2 lbs", (Some(2.0), Some("lb"))),
        ("2 cloves", (Some(2.0), Some("clove"))),
        ("2 (8 ounce) packages", (Some(16.0), Some("oz"))),
        ("1 can (15 oz)", (Some(15.0), Some("oz"))),
        ("1 (2 count) package", (Some(1.0), Some("package"))),
        ("12 ct", (Some(12.0), None)),
        ("3 each", (Some(3.0), None)),
        ("1 pinch", (Some(1.0), Some("pinch"))),
        ("500g", (Some(500.0), Some("g"))),
        ("nothing", (None, None)),
    ];
    for (text, (value, unit)) in cases {
        assert_eq!(
            parse_amount(text),
            (*value, unit.map(String::from)),
            "{text:?}"
        );
    }
}

#[test]
fn canonical_units() {
    let cases: &[(Option<&str>, Option<&str>)] = &[
        (Some("tsp"), Some("tsp")),
        (Some("teaspoons"), Some("tsp")),
        (Some("t"), Some("tsp")),
        (Some("T"), Some("tbsp")),
        (Some("Tbsp."), Some("tbsp")),
        (Some("tablespoon"), Some("tbsp")),
        (Some("cups"), Some("cup")),
        (Some("C"), Some("cup")),
        (Some("fl oz"), Some("fl oz")),
        (Some("fluid ounces"), Some("fl oz")),
        (Some("ounces"), Some("oz")),
        (Some("lbs"), Some("lb")),
        (Some("pound"), Some("lb")),
        (Some("grams"), Some("g")),
        (Some("kg"), Some("kg")),
        (Some("ml"), Some("ml")),
        (Some("liters"), Some("l")),
        (Some("pinches"), Some("pinch")),
        (Some("cloves"), Some("clove")),
        (Some("cans"), Some("can")),
        (Some("pkg"), Some("package")),
        (Some("packages"), Some("package")),
        (Some("stalks"), Some("stalk")),
        (Some("heads"), Some("head")),
        (Some("bunches"), Some("bunch")),
        (None, None),
        (Some(""), None),
        (Some("each"), None),
        (Some("whole"), None),
    ];
    for (raw, expected) in cases {
        assert_eq!(canonical_unit(*raw).as_deref(), *expected, "{raw:?}");
    }
}

#[test]
fn a_size_in_parentheses_is_neither_the_amount_nor_in_the_name() {
    let (amount, unit, name) = parse_ingredient_line("24 (6 inch) corn tortillas");
    assert_eq!(
        (amount, unit, clean_name(&name)),
        (Some(24.0), None, "corn tortillas".into())
    );
}

#[test]
fn normalise_name_is_the_merge_key() {
    for (name, expected) in [
        ("Boneless Skinless Chicken Breasts", "chicken breast"),
        ("large eggs", "egg"),
        ("garlic, minced", "garlic"),
        ("finely chopped onion", "onion"),
        ("Tomatoes", "tomato"),
        ("blueberries", "blueberry"),
        ("peaches", "peach"),
        ("cheddar cheese (shredded)", "cheddar cheese"),
        ("diced tomatoes", "diced tomato"),
        ("ground beef", "ground beef"),
        ("lean ground beef", "lean ground beef"),
        ("fresh basil", "fresh basil"),
        ("asparagus", "asparagus"),
        ("hummus", "hummus"),
        ("freshly squeezed lemon juice", "lemon juice"),
        ("cilantro, for garnish", "cilantro"),
        ("jalapeño", "jalapeno"),
    ] {
        assert_eq!(normalise_name(name), expected, "{name}");
    }
}

#[test]
fn fold_accents_for_comparing() {
    assert_eq!(fold_accents("Crème Fraîche"), "creme fraiche");
    assert_eq!(fold_accents("Maïs, jalapeño"), "mais, jalapeno");
}

// --- Options: "X or Y" -----------------------------------------------------------------------------------------

#[test]
fn the_live_lines_offering_options_keep_their_first_option_and_its_amount() {
    let lines = [
        "2 cups turkey gravy (jarred or homemade) or 1 1/2-2 cups chicken gravy",
        "3 tablespoons butter or 3 tablespoons margarine",
        "6 ounces cream cheese or 4 ounces sour cream",
        "1 (6 ounce) box chicken flavor stuffing mix or 1 package turkey stuffing mix",
        "2 tablespoons cold butter",
    ];
    let hot_turkey = recipe("hot-turkey", 6, lines.iter().map(|l| line_ing(l)).collect());
    let b = boxed(2, &[hot_turkey]);
    assert_eq!(
        order_lines(&b),
        vec![
            // ⅔ cup on the unit ladder (kitchen fractions to two places), as the recipe page shows it.
            ("Turkey gravy".into(), Some(0.67), Unit::Cup),
            ("Cream cheese".into(), Some(2.0), Unit::Oz),
            ("Chicken flavor stuffing mix".into(), Some(2.0), Unit::Oz),
        ]
    );
    assert_eq!(pantry_names(&b), vec!["butter"]);
}

fn assert_clean(cases: &[(&str, &str)]) {
    for (name, shown) in cases {
        assert_eq!(clean_name(name), *shown, "{name}");
    }
}

#[test]
fn a_name_offering_options_is_named_after_the_first() {
    assert_clean(&[
        (
            "Turkey gravy (jarred or homemade) or 1 1/2-2 cups chicken gravy",
            "turkey gravy",
        ),
        ("cream cheese or 4 ounces sour cream", "cream cheese"),
        (
            "cream of mushroom soup or 1 (10 3/4 ounce) can cream of chicken soup",
            "cream of mushroom soup",
        ),
        (
            "boneless skinless chicken breasts or thighs",
            "chicken breasts",
        ),
        ("ground beef (or ground turkey)", "ground beef"),
        ("heavy cream, or half-and-half", "heavy cream"),
        ("sour cream/plain yogurt", "sour cream"),
        ("dry white wine or chicken broth", "dry white wine"),
        ("either rice or quinoa", "rice"),
        ("or 2 cups chicken broth", "chicken broth"),
        ("or more chicken broth", "chicken broth"),
    ]);
}

#[test]
fn an_option_that_only_describes_takes_the_ingredient_another_names() {
    assert_clean(&[
        ("red or green bell pepper", "red bell pepper"),
        (
            "red, green, or yellow bell pepper, sliced",
            "red bell pepper",
        ),
        ("fresh or frozen corn kernels", "fresh corn kernels"),
        ("white or brown rice", "white rice"),
        ("light or dark brown sugar", "light brown sugar"),
        (
            "low-sodium or regular chicken broth",
            "low sodium chicken broth",
        ),
        ("whole or 2% milk", "whole milk"),
        ("sweet or hot Italian sausage", "sweet italian sausage"),
        ("fresh or 1 teaspoon dried thyme", "fresh thyme"),
        (
            "chopped fresh or 2 teaspoons dried basil",
            "chopped fresh basil",
        ),
        ("olive or vegetable oil", "olive oil"),
        ("chicken or vegetable broth", "chicken broth"),
        ("corn or flour tortillas", "corn tortillas"),
        ("lemon/lime juice", "lemon juice"),
        ("cheddar or Monterey Jack cheese", "cheddar cheese"),
    ]);
}

#[test]
fn a_first_option_naming_a_food_is_taken_as_written() {
    assert_clean(&[
        ("lemon or 2 tablespoons lemon juice", "lemon"),
        ("chicken or tofu", "chicken"),
        ("chicken or firm tofu", "chicken"),
        ("milk or heavy cream", "milk"),
        ("milk or almond milk", "milk"),
        ("rice or egg noodles", "rice"),
        ("fresh or frozen", "fresh or frozen"),
    ]);
}

#[test]
fn a_first_option_naming_a_variety_takes_the_kind_the_last_ends_with() {
    assert_clean(&[
        ("red wine or balsamic vinegar", "red wine vinegar"),
        ("pinto or black beans", "pinto beans"),
        ("russet or yukon gold potatoes", "russet potatoes"),
        ("white or red wine", "white wine"),
        ("cheddar or monterey jack cheese", "cheddar cheese"),
        ("brown or white rice", "brown rice"),
        ("apple cider or white wine vinegar", "apple cider vinegar"),
        ("sherry or red wine vinegar", "sherry vinegar"),
        ("rice or white vinegar", "rice vinegar"),
        ("jalapeño or serrano peppers", "jalapeño peppers"),
        ("orange or yellow bell pepper", "orange pepper"),
        ("pinto or kidney or black beans", "pinto beans"),
    ]);
}

#[test]
fn a_first_option_naming_a_whole_food_does_not_take_the_kind() {
    assert_clean(&[
        ("chicken or tofu", "chicken"),
        ("lemon or 2 tablespoons lemon juice", "lemon"),
        ("spinach or lettuce", "spinach"),
        ("milk or heavy cream", "milk"),
        ("dry white wine or chicken broth", "dry white wine"),
        ("rice or egg noodles", "rice"),
        ("dry sherry or chicken broth", "dry sherry"),
        ("quinoa or brown rice", "quinoa"),
        ("honey or brown sugar", "honey"),
        ("chickpeas or black beans", "chickpeas"),
        ("water or chicken broth", "water"),
    ]);
}

#[test]
fn or_inside_a_word_and_and_offer_no_options() {
    assert_clean(&[
        ("orange", "orange"),
        ("fresh oregano", "fresh oregano"),
        ("Worcestershire sauce", "worcestershire sauce"),
        ("pork tenderloin", "pork tenderloin"),
        ("corn", "corn"),
        ("orzo", "orzo"),
        ("salt and pepper", "salt and pepper"),
        ("half-and-half", "half and half"),
        ("macaroni and cheese", "macaroni and cheese"),
        ("chicken thighs w/ skin", "chicken thighs with skin"),
        ("chili/garlic sauce", "chili garlic sauce"),
        ("Cajun/Creole seasoning", "cajun creole seasoning"),
        ("2% milk", "2% milk"),
    ]);
}

#[test]
fn a_name_offering_a_staple_is_a_staple() {
    for name in [
        "butter or 3 tablespoons margarine",
        "butter/margarine",
        "vegetable/canola oil",
        "chicken broth or water",
        "chicken broth, or water",
        "chicken broth (or water)",
        "water or chicken broth",
        "olive or vegetable oil",
        "honey or sugar",
        "salt and/or pepper",
        "fresh parsley, chopped (or 2 teaspoons dried)",
        "fresh or 1 teaspoon dried rosemary",
        "garlic clove, minced (or 1/4 teaspoon garlic powder)",
    ] {
        assert!(is_staple(name, &[]), "{name}");
    }
}

#[test]
fn a_name_offering_no_staple_is_not_one() {
    for name in [
        "turkey gravy or 1 1/2-2 cups chicken gravy",
        "cream cheese or 4 ounces sour cream",
        "milk or cream",
        "red or green bell pepper",
        "fresh oregano or fresh marjoram",
        "sesame or peanut oil",
    ] {
        assert!(!is_staple(name, &[]), "{name}");
    }
}

#[test]
fn a_line_offering_options_merges_with_its_first_option_written_alone() {
    let b = boxed(
        2,
        &[
            recipe(
                "a",
                2,
                vec![line_ing(
                    "1 cup turkey gravy (jarred or homemade) or 1 1/2-2 cups chicken gravy",
                )],
            ),
            recipe("b", 2, vec![ing("Turkey gravy", Some(0.5), Unit::Cup)]),
        ],
    );
    assert_eq!(
        order_lines(&b),
        vec![("Turkey gravy".into(), Some(1.5), Unit::Cup)]
    );
    assert_eq!(b.lines[0].recipe_ids, vec!["a", "b"]);
}

// --- What a product must cover -----------------------------------------------------------------------------------

#[test]
fn sizes_in_base_units() {
    let pounds = to_measure(1.5, Some("lb"));
    assert_eq!(
        (pounds.dimension, pounds.unit.as_deref()),
        (Dimension::Mass, Some("g"))
    );
    assert!((pounds.quantity - 680.39).abs() < 0.01);
    let cups = to_measure(2.0, Some("cup"));
    assert_eq!(
        (cups.dimension, cups.unit.as_deref()),
        (Dimension::Volume, Some("ml"))
    );
    assert!((cups.quantity - 473.18).abs() < 0.01);
    assert_eq!(parse_size("1 gal").and_then(|m| m.unit), Some("ml".into()));
    assert_eq!(parse_size("family size"), None);
    assert_eq!(
        parse_size("12 ct").map(|m| m.dimension),
        Some(Dimension::Count)
    );
}

// --- Search phrases (test_search_terms.py) ---------------------------------------------------------------------

#[test]
fn product_name_is_the_product_as_a_store_sells_it() {
    for (name, product) in [
        ("chopped fresh ginger", "fresh ginger"),
        ("chopped fresh cilantro", "fresh cilantro"),
        ("chopped fresh basil", "fresh basil"),
        ("cubed fresh pineapple", "fresh pineapple"),
        ("chopped cashews", "cashews"),
        ("drained capers", "capers"),
        ("uncooked spaghetti", "spaghetti"),
        ("cooked white rice", "white rice"),
        ("minced garlic clove", "garlic clove"),
        ("packed brown sugar", "brown sugar"),
        ("drained and rinsed black beans", "black beans"),
        ("fresh chopped parsley", "fresh parsley"),
        ("frozen chopped spinach", "frozen spinach"),
        ("inches pita bread", "pita bread"),
        ("8 inch flour tortillas", "flour tortillas"),
        ("of fresh mint", "fresh mint"),
        ("fresh lemon juice", "lemon juice"),
        ("fresh squeezed orange juice", "orange juice"),
        ("fresh breadcrumb", "breadcrumb"),
        ("fresh bread crumbs", "bread crumbs"),
        ("dried chipotle powder", "chipotle powder"),
        ("dried parsley flakes", "parsley flakes"),
        ("fast fry pork chops", "thin cut pork chops"),
    ] {
        assert_eq!(product_name(name), product, "{name}");
    }
}

#[test]
fn product_name_keeps_names_that_already_are_products() {
    for name in [
        "diced tomatoes",
        "crushed pineapple",
        "sliced water chestnuts",
        "instant minced garlic",
        "peeled and deveined shrimp",
        "fresh basil",
        "dried cilantro",
        "lean ground chicken",
        "dark sesame oil",
        "red snapper fillets",
        "fresh and frozen peas",
        "2% low fat milk",
        "tortellini",
        "chipotle mayonnaise",
        "chopped",
        "golden raisins",
    ] {
        assert_eq!(product_name(name), name, "{name}");
    }
}

#[test]
fn product_name_is_lower_case_with_single_spaces() {
    assert_eq!(
        product_name("  Chopped   Fresh Cilantro "),
        "fresh cilantro"
    );
}

#[test]
fn search_terms_start_with_the_product_name_and_get_broader() {
    let cases: &[(&str, &[&str])] = &[
        ("drained capers", &["capers"]),
        ("tortellini", &["tortellini"]),
        (
            "lean ground chicken",
            &["lean ground chicken", "ground chicken"],
        ),
        ("dark sesame oil", &["dark sesame oil", "sesame oil"]),
        (
            "red snapper fillets",
            &["red snapper fillets", "snapper fillets"],
        ),
        ("chopped fresh ginger", &["fresh ginger", "ginger"]),
        ("fresh and frozen peas", &["fresh and frozen peas", "peas"]),
        (
            "dried chipotle powder",
            &["chipotle powder", "chipotle chile pepper"],
        ),
        (
            "ancho chili powder",
            &["ancho chili powder", "ancho chile pepper"],
        ),
        (
            "frozen oriental style vegetables",
            &[
                "frozen oriental style vegetables",
                "frozen asian style vegetables",
                "oriental style vegetables",
            ],
        ),
        ("2% low fat milk", &["2% low fat milk"]),
    ];
    for (name, terms) in cases {
        assert_eq!(search_terms(name), *terms, "{name}");
        assert_eq!(search_terms(name)[0], product_name(name));
    }
}
