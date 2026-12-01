//! The core's ingredient → allergen table (ticket #93): pinned cases, case- and plural-insensitive matching, and
//! the Agent's `contains` kept only for a name the table doesn't know. Removing a table row (milk's, say) fails
//! the pinned cases here.

use hellofork_core::allergens::{Lookup, derive, ingredient_allergens, lookup};
use hellofork_core::types::Allergen::{self, *};
use hellofork_core::types::{Ingredient, RecipeDraft, Unit};

/// The table's answer for a name, the Agent saying nothing.
fn table(name: &str) -> Vec<Allergen> {
    ingredient_allergens(name, &[])
}

#[test]
fn pinned_table_cases() {
    let cases: &[(&str, &[Allergen])] = &[
        ("Soy sauce", &[Soy, Wheat]),
        ("Butter", &[Milk]),
        ("Parmesan", &[Milk]),
        ("Tahini", &[Sesame]),
        ("Shrimp", &[Shellfish]),
        ("Flour tortilla", &[Wheat]),
        ("Peanut butter", &[Peanuts]),
        ("Olive oil", &[]),
        // More that a meal kit uses every week.
        ("Milk", &[Milk]),
        ("Whole milk", &[Milk]),
        ("Grated Parmesan cheese", &[Milk]),
        ("Sour cream", &[Milk]),
        ("Large eggs", &[Eggs]),
        ("Mayonnaise", &[Eggs]),
        ("Skin-on salmon fillets", &[Fish]),
        ("Fish sauce", &[Fish]),
        ("Sliced almonds", &[TreeNuts]),
        ("Panko breadcrumbs", &[Wheat]),
        ("Orzo", &[Wheat]),
        ("Firm tofu", &[Soy]),
        ("Bean curd", &[Soy]),
        ("Naan", &[Milk, Wheat]),
        ("Fresh fettuccine", &[Eggs, Wheat]),
        ("Cashew milk", &[TreeNuts]),
        ("Butter beans", &[]),
        ("Bay leaves", &[]),
        ("Walnut halves", &[TreeNuts]),
        ("Dried chilies", &[]),
        ("Toasted sesame oil", &[Sesame]),
        ("Boneless skinless chicken breasts", &[]),
        ("Jasmine rice", &[]),
        ("Garlic", &[]),
        // Look-alikes: the longer phrase wins.
        ("Almond flour", &[TreeNuts]),
        ("Rice flour", &[]),
        ("Corn tortillas", &[]),
        ("Coconut milk", &[]),
        ("Eggplant", &[]),
        ("Butternut squash", &[]),
        ("Water chestnuts", &[]),
        ("Ground nutmeg", &[]),
    ];
    for (name, want) in cases {
        assert_eq!(table(name), *want, "{name}");
        assert!(
            matches!(lookup(name), Lookup::Known(_)),
            "{name}: {:?}",
            lookup(name)
        );
    }
}

#[test]
fn matching_is_case_and_plural_insensitive() {
    for name in ["SOY SAUCE", "soy sauce", "Soy Sauces"] {
        assert_eq!(table(name), [Soy, Wheat], "{name}");
    }
    for name in ["shrimp", "Shrimps", "PRAWNS", "Prawn"] {
        assert_eq!(table(name), [Shellfish], "{name}");
    }
    for name in ["Flour tortillas", "FLOUR TORTILLA"] {
        assert_eq!(table(name), [Wheat], "{name}");
    }
    for name in ["Anchovies", "anchovy"] {
        assert_eq!(table(name), [Fish], "{name}");
    }
    assert_eq!(table("Crème fraîche"), [Milk]);
    assert_eq!(table("Half-and-half"), [Milk]);
}

#[test]
fn the_table_overrules_the_agent_on_a_name_it_knows() {
    assert_eq!(
        ingredient_allergens("Olive oil", &[Milk, Soy]),
        Vec::<Allergen>::new()
    );
    assert_eq!(ingredient_allergens("Soy sauce", &[]), [Soy, Wheat]);
    assert_eq!(ingredient_allergens("Butter", &[Peanuts]), [Milk]);
}

#[test]
fn an_unknown_ingredient_keeps_the_agents_contains() {
    assert_eq!(lookup("Gochugaru"), Lookup::Unknown);
    assert_eq!(
        ingredient_allergens("Gochugaru", &[]),
        Vec::<Allergen>::new()
    );
    assert_eq!(ingredient_allergens("Gochugaru", &[Sesame]), [Sesame]);
    assert_eq!(
        ingredient_allergens("Mystery spice blend", &[Fish, Fish]),
        [Fish]
    );
    assert_eq!(
        ingredient_allergens("Vegan protein crumbles", &[Wheat, Soy]),
        [Soy, Wheat]
    );
}

/// A name the table knows only part of keeps both sides: the table's floor and the Agent's flags.
#[test]
fn a_partly_known_ingredient_keeps_the_table_and_the_agent() {
    assert_eq!(lookup("Chicken teriyaki marinade"), Lookup::Partial(vec![]));
    assert_eq!(
        ingredient_allergens("Chicken teriyaki marinade", &[Soy, Wheat]),
        [Soy, Wheat]
    );
    assert_eq!(
        ingredient_allergens("Creamy peanut butter", &[Soy]),
        [Peanuts, Soy]
    );
}

fn ingredient(id: &str, name: &str, contains: &[Allergen]) -> Ingredient {
    Ingredient {
        id: id.into(),
        name: name.into(),
        amount: Some(1.0),
        unit: Unit::Count,
        pantry: false,
        note: None,
        contains: contains.to_vec(),
    }
}

#[test]
fn a_recipes_allergens_are_the_union_of_its_ingredients() {
    let mut draft: RecipeDraft = serde_json::from_value(serde_json::json!({
        "title": "T", "subtitle": "S", "description": "D", "totalMinutes": 30, "prepMinutes": 10,
        "difficulty": "easy", "tags": [], "preferences": [], "mainProtein": "shrimp",
        "allergens": ["fish", "tree_nuts"], "utensils": [], "baseServings": 2, "ingredients": [],
        "nutrition": {"energyKcal": 500, "fatG": 1, "saturatedFatG": 1, "carbohydrateG": 1, "sugarG": 1,
            "dietaryFiberG": 1, "proteinG": 1, "cholesterolMg": 1, "sodiumMg": 1},
        "steps": [], "photoQuery": "q"
    }))
    .unwrap();
    draft.ingredients = vec![
        ingredient("i1", "Shrimp", &[]),
        ingredient("i2", "Soy sauce", &[Soy]),
        ingredient("i3", "Unsalted butter", &[]),
        ingredient("i4", "Gochugaru", &[Sesame]),
        ingredient("i5", "Jasmine rice", &[Fish]),
    ];
    derive(&mut draft);
    assert_eq!(draft.allergens, [Milk, Sesame, Shellfish, Soy, Wheat]);
    let contains: Vec<Vec<Allergen>> = draft
        .ingredients
        .iter()
        .map(|i| i.contains.clone())
        .collect();
    assert_eq!(
        contains,
        [
            vec![Shellfish],
            vec![Soy, Wheat],
            vec![Milk],
            vec![Sesame],
            vec![]
        ]
    );
}
