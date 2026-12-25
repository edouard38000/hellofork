//! The core's ingredient → allergen table (ticket #93): pinned cases, case- and plural-insensitive matching, and
//! the Agent's `contains` kept only for a name the table doesn't know. Removing a table row (milk's, say) fails
//! the pinned cases here.

use hellofork_core::allergens::{Lookup, derive, ingredient_allergens, lookup};
use hellofork_core::shopping::clean_name;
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

/// What a product that says it is free from something still warns about, the Agent saying nothing. A claim clears
/// the allergen it names, in the name of one plain food. In any doubt the warning stays: a false alarm is a nuisance,
/// a missed allergen can hurt someone.
#[test]
fn a_free_from_claim_clears_only_what_it_names() {
    let cases: &[(&str, &[Allergen])] = &[
        // Gluten-free clears wheat.
        ("Gluten-free spaghetti", &[]),
        ("Gluten free breadcrumbs", &[]),
        ("Gluten-free all-purpose flour", &[]),
        ("Gluten-free burger buns", &[]),
        ("2 small gluten-free flour tortillas", &[]),
        ("Fresh gluten-free pasta", &[Eggs]),
        ("Gluten-free egg noodles", &[Eggs]),
        ("Gluten-free ravioli", &[Eggs, Milk]),
        ("Gluten-free soy sauce", &[Soy]),
        ("Gluten-free hoisin sauce", &[Sesame, Soy]),
        ("Gluten-free oyster sauce", &[Shellfish]),
        ("Gluten-free almond flour bread", &[TreeNuts]),
        // Dairy-free and milk-free clear milk.
        ("Dairy-free butter", &[]),
        ("Plain dairy-free yogurt", &[]),
        ("Dairy-free chocolate chips", &[]),
        ("Dairy-free naan", &[Wheat]),
        ("Dairy-free pesto", &[TreeNuts]),
        ("Dairy-free almond milk", &[TreeNuts]),
        ("Dairy-free soy milk", &[Soy]),
        ("Milk-free chocolate", &[]),
        ("Milk-free almond milk", &[TreeNuts]),
        // Egg-free clears eggs.
        ("Egg-free mayonnaise", &[]),
        ("Egg-free fresh pasta", &[Wheat]),
        ("Egg-free brioche", &[Milk, Wheat]),
        // Nut-free clears tree nuts, peanut-free peanuts.
        ("Nut-free pesto", &[Milk]),
        ("Tree nut-free pesto", &[Milk]),
        ("Nut-free granola", &[]),
        ("Nut-free satay sauce", &[Peanuts, Soy]),
        ("Peanut-free satay sauce", &[Soy]),
        ("Peanut-free almond butter", &[TreeNuts]),
        // The other four work the same way.
        ("Soy-free teriyaki sauce", &[Wheat]),
        ("Sesame-free hoisin sauce", &[Soy, Wheat]),
        ("Fish-free Caesar dressing", &[Eggs, Milk]),
        ("Shellfish-free fish sauce", &[Fish]),
        // Vegan clears milk and eggs, nothing else.
        ("Vegan butter", &[]),
        ("Unsalted vegan butter", &[]),
        ("Vegan mayo", &[]),
        ("Vegan egg noodles", &[Wheat]),
        ("Vegan brioche", &[Wheat]),
        ("Vegan pesto", &[TreeNuts]),
        ("Vegan cashew cheese", &[TreeNuts]),
        ("Vegan soy yogurt", &[Soy]),
        ("Vegan peanut butter chocolate", &[Peanuts]),
        ("Vegan Caesar dressing", &[Fish]),
        // Several claims at once.
        ("Soy-free vegan butter", &[]),
        ("Vegan gluten-free naan", &[]),
        // The food is the allergen itself.
        ("Gluten-free wheat starch", &[Wheat]),
        ("Gluten-free spelt bread", &[Wheat]),
        ("Gluten-free einkorn flour", &[Wheat]),
        ("Gluten-free rye bread", &[Wheat]),
        ("Dairy-free ghee", &[Milk]),
        ("Dairy-free goat cheese", &[Milk]),
        ("Dairy-free sheep milk yogurt", &[Milk]),
        ("Vegan whey protein", &[Milk]),
        ("Vegan dairy ice cream", &[Milk]),
        ("Milk-free milk", &[Milk]),
        ("Egg-free egg noodles", &[Eggs, Wheat]),
        ("Nut-free almond butter", &[TreeNuts]),
        ("Nut-free peanut butter", &[Peanuts]),
        ("Soy-free tofu", &[Soy]),
        ("Shellfish-free oyster sauce", &[Shellfish, Wheat]),
        // The name holds more than one plain food.
        ("Gluten-free pasta with wheat beer", &[Wheat]),
        ("Gluten-free pasta with butter", &[Milk, Wheat]),
        ("Gluten-free pasta and bread", &[Wheat]),
        ("Dairy-free pasta in cream sauce", &[Milk, Wheat]),
        ("Dairy-free pasta, cream cheese", &[Milk, Wheat]),
        ("Vegan burger (cheddar)", &[Milk]),
        ("Vegan burger - cheddar", &[Milk]),
        ("Vegan burger\ncheddar", &[Milk]),
        ("Vegan chocolate may contain milk", &[Milk]),
        ("Dairy-free half-and-half", &[Milk]),
        ("Vegan butter, softened", &[Milk]),
        // The claim is about another food, or there is none.
        ("Pine nut-free pesto", &[Milk, TreeNuts]),
        ("Raw egg-free mayonnaise", &[Eggs]),
        ("Cow's milk-free feta", &[Milk]),
        ("Cheddar vegan burger", &[Milk]),
        ("Coconut dairy-free yogurt", &[Milk]),
        ("Egg free range", &[Eggs]),
        ("Milk free of antibiotics", &[Milk]),
        ("Vegan-fed chicken eggs", &[Eggs]),
        ("Vegan-ish butter", &[Milk]),
        ("Vegan-style cheese", &[Milk]),
        ("Vegan-optional cheese", &[Milk]),
        // A choice, a condition or a "not": nobody knows which one goes in the pan.
        ("Butter or vegan butter", &[Milk]),
        ("Vegan or regular butter", &[Milk]),
        ("Regular or gluten-free pasta", &[Wheat]),
        ("Gluten-free pasta or regular", &[Wheat]),
        ("Gluten-free/regular pasta", &[Wheat]),
        ("Gluten-free flour (all-purpose works too)", &[Wheat]),
        ("Gluten-free pasta if needed", &[Wheat]),
        ("Gluten-free pasta?", &[Wheat]),
        ("Not gluten-free soy sauce", &[Soy, Wheat]),
        ("Non-vegan butter", &[Milk]),
        ("Half-vegan cheese", &[Milk]),
        // Behind the food or a comma, where the shopping list drops the claim and asks for the ordinary product.
        ("Soy sauce (gluten-free)", &[Soy, Wheat]),
        ("Pasta, gluten-free", &[Wheat]),
        ("Spaghetti gluten free", &[Wheat]),
        ("Vegan, gluten-free naan", &[Milk, Wheat]),
        // Words that promise less than they seem to, or something else.
        ("Lactose-free milk", &[Milk]),
        ("Plant-based butter", &[Milk]),
        ("Non-dairy milk", &[Milk]),
        ("Wheat-free bread", &[Wheat]),
        ("Eggless mayonnaise", &[Eggs]),
        ("Fat-free milk", &[Milk]),
        ("Cage-free eggs", &[Eggs]),
        // Plant milks and butters keep their nuts and soy.
        ("Almond milk", &[TreeNuts]),
        ("Cashew butter", &[TreeNuts]),
        ("Soy milk", &[Soy]),
    ];
    let wrong: Vec<_> = cases
        .iter()
        .map(|(name, want)| (name, table(name), want))
        .filter(|(_, got, want)| got != *want)
        .collect();
    assert!(wrong.is_empty(), "(name, got, wanted): {wrong:#?}");
}

/// A claim never overrules the Agent: vegan butters are often made of soy or nuts, and a product the Agent flagged
/// in spite of its name is in doubt.
#[test]
fn a_free_from_product_keeps_every_allergen_the_agent_flagged() {
    assert_eq!(
        ingredient_allergens("Vegan butter", &[TreeNuts, Soy]),
        [Soy, TreeNuts]
    );
    assert_eq!(
        ingredient_allergens("Nut-free granola", &[Milk, Wheat]),
        [Milk, Wheat]
    );
    assert_eq!(
        ingredient_allergens("Gluten-free spaghetti", &[Wheat]),
        [Wheat]
    );
}

/// The shopping list asks for the product the claim was believed for. It drops a claim behind the food, which is why
/// that one clears nothing.
#[test]
fn the_shopping_list_keeps_a_claim_in_front_of_the_food() {
    assert_eq!(clean_name("Gluten-free soy sauce"), "gluten free soy sauce");
    assert_eq!(clean_name("Unsalted vegan butter"), "unsalted vegan butter");
    assert_eq!(clean_name("Soy sauce (gluten-free)"), "soy sauce");
    assert_eq!(clean_name("Pasta, gluten-free"), "pasta");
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
        "steps": []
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
