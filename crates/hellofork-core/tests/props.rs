//! Property tests for hellofork-core with Ephyra (#7): allergens (health), Recipe scaling and the
//! weekly Box (a wrong amount is a wrong order), names and weeks. The setup is cutroom's
//! (`crates/cutroom-core/tests/props.rs`): generators in `tests/props/`, CI on a fixed
//! `EPHYRA_SEED`, a nightly run on a new seed.
//!
//! The defaults below keep CI fast. A longer local run:
//! `EPHYRA_TESTS=5000 EPHYRA_BUDGET_MS=60000 cargo test -p hellofork-core --test props`.
//! A failure prints an `EPHYRA_REPLAY=seed:iteration` line that reruns exactly that case.
//!
//! A normal run replays and saves its counterexamples in the tracked `.ephyra/regressions/`.
//! A long run (the ignored `__ephyra_check_*` tests Ephyra adds, run with `ephyra check`) keeps its
//! own in `.ephyra/long-runs/`, which git ignores and normal runs don't read: see [`props`].
//! `EPHYRA_REGRESSIONS_DIR` still overrides both.

use std::collections::BTreeSet;
use std::path::Path;

use ephyra::prelude::*;
use hellofork_core::allergens::{
    Lookup, NEUTRAL, TABLE, ingredient_allergens, lookup, mentions, words,
};
use hellofork_core::recipes::scale::{kitchen_amount, scale_amount};
use hellofork_core::recipes::{check_draft, scale_step_text, warnings};
use hellofork_core::shopping::names::singularise;
use hellofork_core::shopping::{
    BoxMarks, amount_label, build_box, clean_name, is_staple, normalise_name,
};
use hellofork_core::types::{Allergen, Plan, RecipeCard, RecipeDraft, Unit};
use hellofork_core::video::card_for;
use hellofork_core::weeks;

#[path = "props/allergen_names.rs"]
mod allergen_names;
#[path = "props/amounts.rs"]
mod amounts;
#[path = "props/names.rs"]
mod names;
#[path = "props/picks.rs"]
mod picks;
#[path = "props/step_text.rs"]
mod step_text;

use allergen_names::{AgentSaid, Claimed, Padded, Plural, Stuck, Styled, TwoFoods};
use amounts::{Amount, Family, TwoFactors, family, same_dimension, size};
use names::{Name, Shift};
use picks::Picks;
use step_text::{OneAmount, Text};

// ---------------------------------------------------------------- generators

fn styled_phrases() -> BoxGen<Styled> {
    allergen_names::styled
        .with_shrink(allergen_names::shrink_styled)
        .boxed()
}

fn plural_phrases() -> BoxGen<Plural> {
    allergen_names::plural_phrase.boxed()
}

fn padded_phrases() -> BoxGen<Padded> {
    allergen_names::padded
        .with_shrink(allergen_names::shrink_padded)
        .boxed()
}

fn agent_names() -> BoxGen<AgentSaid> {
    allergen_names::agent_said
        .with_shrink(allergen_names::shrink_agent_said)
        .boxed()
}

fn stuck_phrases() -> BoxGen<Stuck> {
    allergen_names::stuck.boxed()
}

fn claimed_foods() -> BoxGen<Claimed> {
    allergen_names::claimed
        .with_shrink(allergen_names::shrink_claimed)
        .boxed()
}

fn two_foods() -> BoxGen<TwoFoods> {
    allergen_names::two_foods.boxed()
}

fn amounts() -> BoxGen<Amount> {
    amounts::amount.boxed()
}

fn two_factors() -> BoxGen<TwoFactors> {
    amounts::two_factors.boxed()
}

fn any_texts() -> BoxGen<Text> {
    step_text::any_text
        .with_shrink(step_text::shrink_text)
        .boxed()
}

fn realistic_steps() -> BoxGen<Text> {
    step_text::realistic
        .with_shrink(step_text::shrink_text)
        .boxed()
}

fn prose_without_units() -> BoxGen<Text> {
    step_text::prose_without_units
        .with_shrink(step_text::shrink_text)
        .boxed()
}

fn prose_with_labels() -> BoxGen<Text> {
    step_text::prose_with_labels
        .with_shrink(step_text::shrink_text)
        .boxed()
}

fn one_amounts() -> BoxGen<OneAmount> {
    step_text::one_amount.boxed()
}

fn picks() -> BoxGen<Picks> {
    picks::picks.with_shrink(picks::shrink_picks).boxed()
}

fn names() -> BoxGen<Name> {
    names::name.with_shrink(names::shrink_name).boxed()
}

fn phrases() -> BoxGen<String> {
    names::phrase.boxed()
}

fn dates() -> BoxGen<chrono::NaiveDate> {
    names::date.boxed()
}

fn shifts() -> BoxGen<Shift> {
    names::shift.boxed()
}

// ---------------------------------------------------------------- config

/// Where a normal run replays and saves counterexamples: tracked, so a bug found once stays
/// checked on every run.
const REGRESSIONS: &str = ".ephyra/regressions";

/// Where a long run saves its counterexamples: ignored by git and never read by a normal run, so
/// a long run leaves no change a builder could commit by mistake.
const LONG_RUN_REGRESSIONS: &str = ".ephyra/long-runs";

/// The ignored test Ephyra adds for a property's long run is `__ephyra_check_<property>`, and it
/// builds its config from the same expression as the property. The test harness names the thread
/// a test runs on after the test, which is the only thing that tells the two apart.
fn regressions_dir() -> &'static str {
    let long_run = std::thread::current().name().is_some_and(|test| {
        test.rsplit("::")
            .next()
            .unwrap_or(test)
            .starts_with("__ephyra_check_")
    });
    if long_run {
        LONG_RUN_REGRESSIONS
    } else {
        REGRESSIONS
    }
}

/// The config of every property: `tests` inputs, with its counterexamples in the folder of the
/// run it's in ([`regressions_dir`]).
fn props(tests: u64) -> Config {
    Config::default()
        .tests(tests)
        .regressions_dir(regressions_dir())
}

#[test]
fn long_runs_keep_their_counterexamples_out_of_the_tracked_regressions() {
    assert_eq!(props(1).regressions.dir, Path::new(REGRESSIONS));
    assert!(props(1).regressions.replay);
    for (thread, folder) in [
        (
            "props::__ephyra_check_box_lines_are_the_exact_sums_on_the_ladder",
            LONG_RUN_REGRESSIONS,
        ),
        ("__ephyra_check_x", LONG_RUN_REGRESSIONS),
        ("box_lines_are_the_exact_sums_on_the_ladder", REGRESSIONS),
        ("a__ephyra_check_b", REGRESSIONS),
    ] {
        let dir = std::thread::Builder::new()
            .name(thread.into())
            .spawn(|| props(1).regressions.dir)
            .unwrap()
            .join()
            .unwrap();
        assert_eq!(dir, Path::new(folder), "on thread {thread}");
    }
}

/// Every property takes its config from [`props`], so none has a long run that writes into the
/// tracked regressions.
#[test]
fn every_property_picks_its_regressions_folder() {
    let source = include_str!("props.rs");
    let attribute = concat!("#[ephyra", "::test(");
    let properties: Vec<&str> = source
        .lines()
        .filter(|l| l.trim_start().starts_with(attribute))
        .collect();
    assert!(
        properties.len() >= 18,
        "found {} properties",
        properties.len()
    );
    for line in properties {
        let config = &line.trim_start()[attribute.len()..];
        assert!(
            config.starts_with("config = props("),
            "a property without props(): {line}"
        );
    }
}

/// The generators' fixed lists say what they claim.
#[test]
fn the_generators_lists_hold() {
    assert!(
        allergen_names::overlaps_exist(),
        "no neutral word starts a table phrase"
    );
    for name in picks::PLAIN {
        assert!(!is_staple(name, &[]), "{name} is a Staple");
    }
    for name in picks::OILS {
        assert!(is_staple(name, &[]), "{name} is no Staple");
    }
    assert!(is_staple("Water", &[]));
    // The words `agent_said` draws as neutral or unknown are no table phrase, and the only table
    // phrase made of neutral words alone is "half and half".
    let phrases: BTreeSet<Vec<String>> = TABLE.iter().map(|(p, _)| words(p)).collect();
    for w in NEUTRAL.iter().chain(allergen_names::UNKNOWN_WORDS) {
        assert!(!phrases.contains(&words(w)), "{w} is a table phrase");
    }
    let neutral: BTreeSet<String> = NEUTRAL.iter().flat_map(|w| words(w)).collect();
    let all_neutral: Vec<&str> = TABLE
        .iter()
        .filter(|(p, _)| words(p).iter().all(|w| neutral.contains(w)))
        .map(|(p, _)| *p)
        .collect();
    assert_eq!(all_neutral, ["half and half"]);
}

// ---------------------------------------------------------------- allergens (property 1)

fn allergens_of(name: &str) -> Vec<Allergen> {
    ingredient_allergens(name, &[])
}

/// `None` when every allergen of `want` is in `name`'s; else the message.
fn misses(name: &str, want: &[Allergen]) -> Option<String> {
    let got = allergens_of(name);
    let missing: Vec<_> = want.iter().filter(|a| !got.contains(a)).collect();
    (!missing.is_empty()).then(|| {
        format!(
            "{name:?}: lookup {:?}, allergens {got:?}, missing {missing:?}",
            lookup(name)
        )
    })
}

/// A table phrase in any case, with accents the matcher folds, its words joined by spaces,
/// hyphens, commas or slashes, has the table's allergens.
#[ephyra::test(config = props(1000), gen = styled_phrases())]
fn a_table_phrase_in_any_case_or_accents_keeps_its_allergens(s: Styled) -> TestResult {
    let name = s.name();
    classify(name != s.phrase.text, "restyled");
    classify(s.phrase.text.contains(' '), "several words");
    match misses(&name, s.phrase.allergens) {
        None => TestResult::Pass,
        Some(m) => TestResult::fail(m),
    }
}

/// A table phrase with its last word made plural has the table's allergens.
#[ephyra::test(config = props(1000), gen = plural_phrases())]
fn a_plural_table_phrase_keeps_its_allergens(p: Plural) -> TestResult {
    let name = p.name();
    classify(!p.phrase.allergens.is_empty(), "has allergens");
    match misses(&name, p.phrase.allergens) {
        None => TestResult::Pass,
        Some(m) => TestResult::fail(m),
    }
}

/// A table phrase with neutral words and numbers around it ("2 green bean curd", "fresh peanut
/// butter, chopped") has the table's allergens: a neutral word never swallows the phrase's start.
#[ephyra::test(config = props(1000), gen = padded_phrases())]
fn neutral_words_around_a_table_phrase_keep_its_allergens(p: Padded) -> TestResult {
    let name = p.name();
    classify(
        !p.before.is_empty() || !p.after.is_empty(),
        "neutral words around",
    );
    classify(!p.phrase.allergens.is_empty(), "has allergens");
    match misses(&name, p.phrase.allergens) {
        None => TestResult::Pass,
        Some(m) => TestResult::fail(m),
    }
}

// ---------------------------------------------------------------- allergens (property 2)

/// When the table knows only part of a name, or none of it, the Agent's allergens all stay, with
/// every allergen the known phrases name; the list is sorted (by JSON name) without repeats.
#[ephyra::test(config = props(1000), gen = agent_names())]
fn partial_and_unknown_never_drop_the_agents_allergens(a: AgentSaid) -> TestResult {
    let name = a.name();
    let got = ingredient_allergens(&name, &a.agent);
    // What the table must say, from how the name was built: no table phrase (and no "half and
    // half", the one phrase made of neutral words) is Unknown; a name with an unknown word is never
    // Known.
    let has_phrase =
        a.words.iter().any(|w| TABLE.iter().any(|(p, _)| p == w)) || name.contains("half and half");
    let has_unknown = a
        .words
        .iter()
        .any(|w| allergen_names::UNKNOWN_WORDS.contains(w));
    let looked = lookup(&name);
    let right_kind = match &looked {
        Lookup::Known(_) => has_phrase && !has_unknown,
        // Overlapping phrases all count (#8), so a name of table phrases and neutral words is
        // never Partial ("sweet potato starch" is Known).
        Lookup::Partial(_) => has_phrase && has_unknown,
        Lookup::Unknown => !has_phrase,
    };
    if !right_kind {
        return TestResult::fail(format!(
            "{name:?}: {looked:?}, but table phrase {has_phrase}, unknown word {has_unknown}"
        ));
    }
    let floor: Vec<Allergen> = match looked {
        Lookup::Known(_) => {
            classify(true, "known");
            return TestResult::Pass;
        }
        Lookup::Partial(found) => {
            classify(true, "partial");
            found
        }
        Lookup::Unknown => {
            classify(true, "unknown");
            Vec::new()
        }
    };
    classify(!a.agent.is_empty(), "the Agent flagged some");
    if let Some(dropped) = a.agent.iter().chain(&floor).find(|x| !got.contains(x)) {
        return TestResult::fail(format!(
            "{name:?} with the Agent's {:?}: got {got:?}, dropped {dropped:?}",
            a.agent
        ));
    }
    let order: Vec<usize> = got
        .iter()
        .map(|x| {
            allergen_names::ALLERGENS
                .iter()
                .position(|y| y == x)
                .expect("one of the nine")
        })
        .collect();
    TestResult::check(
        order.windows(2).all(|w| w[0] < w[1]),
        format!("{got:?} is not sorted without repeats"),
    )
}

// ---------------------------------------------------------------- allergens: "free from" claims

/// A claim ("gluten-free", "vegan") removes no allergen but the ones it names, and none the Agent
/// flagged, wherever it stands and whatever the food.
#[ephyra::test(config = props(2000), gen = claimed_foods())]
fn a_claim_never_removes_an_allergen_it_does_not_name(c: Claimed) -> TestResult {
    let name = c.name();
    let got = ingredient_allergens(&name, &c.agent);
    let unclaimed = allergens_of(&c.unclaimed());
    classify(
        unclaimed.iter().any(|a| !got.contains(a)),
        "cleared something",
    );
    let lost: Vec<_> = unclaimed
        .iter()
        .filter(|a| !c.may_clear(**a))
        .chain(&c.agent)
        .filter(|a| !got.contains(a))
        .collect();
    TestResult::check(
        lost.is_empty(),
        format!(
            "{name:?}: {:?}, allergens {got:?}, lost {lost:?}",
            lookup(&name)
        ),
    )
}

/// A claim clears nothing once the name holds another food: "gluten-free pasta with bread", "cheddar vegan burger".
#[ephyra::test(config = props(2000), gen = two_foods())]
fn a_claim_clears_nothing_beside_another_food(t: TwoFoods) -> TestResult {
    let name = t.name();
    let got = allergens_of(&name);
    let mut lost = allergens_of(&t.unclaimed());
    classify(!lost.is_empty(), "has allergens");
    lost.retain(|a| !got.contains(a));
    TestResult::check(
        lost.is_empty(),
        format!("{name:?}: allergens {got:?}, lost {lost:?}"),
    )
}

/// A name with a claim reads the same in capitals, with accents, and with other spaces or hyphens
/// between its words.
#[ephyra::test(config = props(1000), gen = claimed_foods())]
fn a_claim_reads_the_same_however_it_is_written(c: Claimed) -> TestResult {
    let name = c.name();
    let spaced = name.replace('-', " ");
    let read = lookup(&name);
    classify(read != lookup(&c.unclaimed()), "the claim counts");
    let differs = [
        name.to_uppercase(),
        name.chars().map(allergen_names::accented).collect(),
        name.replace(' ', "  "),
        name.replace(' ', "\t"),
        name.replace('-', "\u{2011}"),
        spaced.replace(' ', "-"),
        spaced,
    ]
    .into_iter()
    .find(|other| lookup(other) != read);
    match differs {
        None => TestResult::Pass,
        Some(other) => TestResult::fail(format!(
            "{name:?}: {read:?}, but {other:?}: {:?}",
            lookup(&other)
        )),
    }
}

/// What a claim clears, the shopping list still asks for: a claim that counts is in the name the
/// Box shows and the store is searched for.
#[ephyra::test(config = props(1000), gen = claimed_foods())]
fn a_claim_that_clears_stays_on_the_shopping_list(c: Claimed) -> TestResult {
    let name = c.name();
    let shown = clean_name(&name);
    let got = allergens_of(&name);
    let mut cleared = allergens_of(&c.unclaimed());
    cleared.retain(|a| !got.contains(a));
    classify(!cleared.is_empty(), "cleared something");
    let unsaid = cleared.iter().find(|a| {
        !c.claims
            .iter()
            .any(|(said, clears)| clears.contains(a) && mentions(&shown, said))
    });
    TestResult::check(
        unsaid.is_none(),
        format!("{name:?} is {shown:?} on the list, which leaves out why {unsaid:?} was cleared"),
    )
}

/// Any text can be read as an ingredient, a claim before it or not: nothing panics, and the
/// Agent's allergens stay unless the table knows every word.
#[ephyra::test(config = props(2000), gen = any_texts())]
fn any_text_can_be_read_as_an_ingredient(t: Text) -> TestResult {
    let text = t.text();
    let _ = mentions(&text, &text);
    let agent = allergen_names::ALLERGENS;
    for claim in ["", "Vegan ", "Gluten-free "] {
        let name = format!("{claim}{text}");
        let read = lookup(&name);
        let known = matches!(read, Lookup::Known(_));
        classify(known, "known");
        if known && !claim.is_empty() {
            return TestResult::fail(format!("{name:?}: {read:?} in spite of its claim"));
        }
        if !known && ingredient_allergens(&name, &agent) != agent {
            return TestResult::fail(format!("{name:?}: {read:?} drops what the Agent flagged"));
        }
    }
    TestResult::Pass
}

// ---------------------------------------------------------------- the never-use list

/// A food and its plural are one food on the never-use list, whichever of the two the person wrote.
#[ephyra::test(config = props(1000), gen = plural_phrases())]
fn a_food_and_its_plural_mention_each_other(p: Plural) -> TestResult {
    let (one, many) = (p.phrase.text, p.name());
    classify(one != many, "has a plural");
    TestResult::check(
        mentions(&many, one) && mentions(one, &many),
        format!("{one:?} and {many:?}"),
    )
}

/// So is a food in other capitals, with accents, or with other marks between its words.
#[ephyra::test(config = props(1000), gen = styled_phrases())]
fn a_food_is_mentioned_however_it_is_written(s: Styled) -> TestResult {
    let (food, name) = (s.phrase.text, s.name());
    classify(food != name, "restyled");
    TestResult::check(
        mentions(&name, food) && mentions(food, &name),
        format!("{food:?} and {name:?}"),
    )
}

/// A food stuck inside a longer word is another food: "egg" isn't in "eggplant".
#[ephyra::test(config = props(1000), gen = stuck_phrases())]
fn a_food_inside_a_longer_word_is_not_mentioned(s: Stuck) -> TestResult {
    let name = s.name();
    TestResult::check(
        !mentions(&name, s.phrase.text),
        format!("{:?} in {name:?}", s.phrase.text),
    )
}

// ---------------------------------------------------------------- what a Recipe says the person avoids

/// `c` as the one ingredient of a Recipe the app kept, and that Recipe's card.
fn kept_with(c: &Claimed) -> (RecipeDraft, RecipeCard) {
    let recipe = picks::template();
    let mut draft = recipe.draft.clone();
    draft.ingredients.truncate(1);
    draft.ingredients[0].name = c.name();
    draft.ingredients[0].contains = c.agent.clone();
    let card = card_for(&recipe.id, &draft, recipe.origin.clone());
    check_draft(&mut draft, &card, None).expect("a Recipe the app keeps");
    (draft, card)
}

fn avoiding(allergens: &[Allergen], never: &[&str]) -> Plan {
    Plan {
        preferences: vec![],
        people: 2,
        recipes_per_week: 3,
        avoid_allergens: allergens.to_vec(),
        avoid_ingredients: never.iter().map(|f| f.to_string()).collect(),
        notes: String::new(),
        diet: None,
        tastes: Default::default(),
        goals: vec![],
        nutrition_goals: vec![],
    }
}

/// A Recipe the app keeps says it has a food the person avoids exactly when one the Agent writes is refused for it.
#[ephyra::test(config = props(500), gen = claimed_foods())]
fn a_kept_recipe_says_what_a_written_one_is_refused_for(c: Claimed) -> TestResult {
    let (mut draft, card) = kept_with(&c);
    let mut plans = vec![
        avoiding(&[], &[c.phrase.text]),
        avoiding(&[], &["kale", "ham"]),
    ];
    plans.extend(allergen_names::ALLERGENS.map(|a| avoiding(&[a], &[])));
    for plan in plans {
        let refused = check_draft(&mut draft, &card, Some(&plan)).is_err();
        let lines = warnings(&draft, &plan);
        if refused != lines.iter().any(|l| l.starts_with("Contains ")) {
            return TestResult::fail(format!(
                "{:?}: refused {refused}, says {lines:?}, avoiding {:?} and {:?}",
                c.name(),
                plan.avoid_allergens,
                plan.avoid_ingredients
            ));
        }
    }
    TestResult::Pass
}

/// Someone who avoids wheat is told something about every food that has wheat, also when its claim clears it, and
/// nothing about any other.
#[ephyra::test(config = props(1000), gen = claimed_foods())]
fn a_claim_never_hides_wheat_from_someone_who_avoids_it(c: Claimed) -> TestResult {
    let (draft, _) = kept_with(&c);
    let flagged = draft.allergens.contains(&Allergen::Wheat);
    let wheat = flagged || allergens_of(&c.unclaimed()).contains(&Allergen::Wheat);
    classify(wheat && !flagged, "cleared by its claim");
    let lines = warnings(&draft, &avoiding(&[Allergen::Wheat], &[]));
    TestResult::check(
        lines.len() == usize::from(wheat),
        format!("{:?}: wheat {wheat}, says {lines:?}", c.name()),
    )
}

// ---------------------------------------------------------------- the unit ladder (property 3)

/// The ladder read twice reads the same, and a volume stays a volume, a weight a weight, any
/// other unit itself.
#[ephyra::test(config = props(2000), gen = amounts())]
fn kitchen_amount_is_idempotent_and_keeps_the_dimension(a: Amount) -> TestResult {
    let once = kitchen_amount(a.value, a.unit);
    let twice = kitchen_amount(once.0, once.1);
    classify(once.1 != a.unit, "moved unit");
    if !same_dimension(a.unit, once.1) {
        return TestResult::fail(format!("{a:?} became {once:?}"));
    }
    TestResult::check(once == twice, format!("{a:?}: {once:?} then {twice:?}"))
}

/// The most the ladder may move an amount, relative to it, from the steps the ladder rounds to
/// (module docs of `recipes::scale`), worked out before the property ran:
/// - volume, from ¼ tsp: kitchen fractions (0 ¼ ⅓ ½ ⅔ ¾ 1) in tsp and cups, quarter tbsp between.
///   The widest relative gap is midway between ⅓ and ½ (0.4167), where a tie goes to ⅓ written
///   0.33: 0.0867 / 0.4167 = 20.8%. So 21%;
/// - weight from 1 oz: half ounces, then quarter pounds from 15¾ oz. Widest at 1.25 oz (to 1½):
///   20%. Between ¼ and 1 oz, quarters: ⅜ oz to ½ is 33⅓%;
/// - counts and cans from ½ (halves), cloves from 1 (whole), grams and millilitres from 1
///   (whole, fives from 100): widest at ¾ count, 1½ clove, 1½ g: 33⅓%.
const VOLUME_BOUND: f64 = 0.21;
const WEIGHT_FROM_ONE_OZ_BOUND: f64 = 0.20;
const ANY_BOUND: f64 = 1.0 / 3.0;

/// The smallest amount the ladder writes in a unit's family (in that family's [`size`]): below
/// it the ladder writes the smallest step, which no relative bound holds.
fn floor(unit: Unit) -> f64 {
    match unit {
        Unit::Tsp | Unit::Tbsp | Unit::FlOz | Unit::Cup => 0.25,
        Unit::Oz | Unit::Lb => 0.25,
        Unit::Count | Unit::Can => 0.5,
        _ => 1.0,
    }
}

/// From each unit's smallest step up, the ladder moves an amount by at most the bound above.
#[ephyra::test(config = props(2000), gen = amounts())]
fn kitchen_amount_error_is_bounded(a: Amount) -> TestResult {
    let (k, unit) = kitchen_amount(a.value, a.unit);
    if matches!(a.unit, Unit::Pinch | Unit::ToTaste) {
        // As given, but for the float-noise rounding every amount gets first (to a millionth).
        return TestResult::check(
            unit == a.unit && (k - a.value).abs() <= 5e-7,
            format!("{a:?} moved to {k} {unit:?}"),
        );
    }
    match off_the_ladder(a, (k, unit)) {
        None => TestResult::Pass,
        Some(m) => TestResult::fail(m),
    }
}

/// Half the step the ladder rounds to in the unit it reads in, in its family's [`size`]: kitchen
/// fractions in tsp (widest gap ¾ to 1, plus the 0.33 written for ⅓), quarter tbsp, kitchen
/// fractions in cups, quarter ounces under 1 oz then half ounces, quarter pounds, whole grams and
/// millilitres then fives from 100, half counts and cans, whole cloves.
fn half_step(amount: f64, unit: Unit) -> f64 {
    match unit {
        Unit::Tsp => 0.125 + 0.005,
        Unit::Tbsp => 0.375,
        Unit::Cup => (0.125 + 0.005) * 48.0,
        Unit::Oz if amount < 1.0 => 0.125,
        Unit::Oz => 0.25,
        Unit::Lb => 2.0,
        Unit::G | Unit::Ml if amount >= 100.0 => 2.5,
        Unit::G | Unit::Ml | Unit::Clove => 0.5,
        _ => 0.25,
    }
}

/// `None` when `read` is within the ladder's bounds of `a`: from the unit's smallest step up, the
/// relative bound above and half a step of the unit it reads in.
fn off_the_ladder(a: Amount, (k, unit): (f64, Unit)) -> Option<String> {
    let exact = size(a.value, a.unit);
    if exact < floor(a.unit) {
        classify(true, "under the smallest step");
        return None;
    }
    let bound = match family(a.unit) {
        Family::Volume(_) => VOLUME_BOUND,
        Family::Weight(_) if exact >= 1.0 => WEIGHT_FROM_ONE_OZ_BOUND,
        _ => ANY_BOUND,
    } + 1e-9;
    let diff = (size(k, unit) - exact).abs();
    let error = diff / exact;
    if error > bound {
        return Some(format!(
            "{a:?} read {k} {unit:?}: {:.1}% off, bound {bound}",
            error * 100.0
        ));
    }
    let half = half_step(k, unit) + 1e-6;
    (diff > half).then(|| format!("{a:?} read {k} {unit:?}: {diff} off, half a step is {half}"))
}

/// More people never means less: an amount scaled by a bigger factor is at least as much.
#[ephyra::test(config = props(2000), gen = two_factors())]
fn scaling_is_monotone_in_the_factor(t: TwoFactors) -> TestResult {
    let a = t.amount;
    let low = scale_amount(a.value, a.unit, t.low);
    let high = scale_amount(a.value, a.unit, t.high);
    classify(low.1 != high.1, "different units");
    TestResult::check(
        size(low.0, low.1) <= size(high.0, high.1) + 1e-9,
        format!(
            "{a:?}: x{} gives {low:?}, x{} gives {high:?}",
            t.low, t.high
        ),
    )
}

/// At factor 1 an amount moves only by the ladder's rounding (within its bounds), pinches and "to
/// taste" not at all, and an amount already on the ladder stays as it is.
#[ephyra::test(config = props(2000), gen = amounts())]
fn factor_one_changes_nothing_beyond_rounding(a: Amount) -> TestResult {
    let at_one = scale_amount(a.value, a.unit, 1.0);
    if matches!(a.unit, Unit::Pinch | Unit::ToTaste) {
        return TestResult::check(
            at_one == (a.value, a.unit),
            format!("{a:?} at x1 is {at_one:?}"),
        );
    }
    if let Some(m) = off_the_ladder(a, at_one) {
        return TestResult::fail(m);
    }
    let again = scale_amount(at_one.0, at_one.1, 1.0);
    TestResult::check(
        again == at_one,
        format!("{a:?}: {at_one:?} at x1 is {again:?}"),
    )
}

// ---------------------------------------------------------------- step text (property 4)

/// Any text at all, at any factor: `scale_step_text` returns (a panic fails the property).
#[ephyra::test(config = props(2000), gen = any_texts())]
fn scale_step_text_never_panics(t: Text) -> bool {
    let _ = scale_step_text(&t.text(), t.factor);
    true
}

/// Factor 1 is a fixed point: a step scaled to any factor, scaled again at factor 1, stays as it
/// is. (The ticket's "factor 1 leaves the text alone" is false as stated, by design: at factor 1,
/// "0.5 tbsp" is rewritten "1½ tsp", `decimals_become_kitchen_fractions_at_the_base_servings` in
/// `recipes/steps.rs`. On any text at all the fixed point fails only on prose like
/// "Step 2 - 1 cup", which `recipes/steps.rs` documents: see #11.)
#[ephyra::test(config = props(2000), gen = realistic_steps())]
fn scaled_step_text_is_a_fixed_point_at_factor_one(t: Text) -> TestResult {
    let text = t.text();
    let once = scale_step_text(&text, t.factor);
    let twice = scale_step_text(&once, 1.0);
    classify(once != text, "rewritten");
    TestResult::check(
        once == twice,
        format!("{text:?} x{} -> {once:?} -> {twice:?}", t.factor),
    )
}

/// Times, temperatures, sizes, plain counts and step numbers stay as written, at any factor.
#[ephyra::test(config = props(500), gen = prose_without_units())]
fn step_text_without_an_amount_stays_as_written(t: Text) -> TestResult {
    let text = t.text();
    let out = scale_step_text(&text, t.factor);
    TestResult::check(out == text, format!("x{}: {text:?} -> {out:?}", t.factor))
}

/// Amounts written as the ingredient list writes them ("1½ tsp", "⅓ cup", "1¼ lb") stay as
/// written at factor 1.
#[ephyra::test(config = props(1000), gen = prose_with_labels())]
fn ladder_amounts_stay_as_written_at_factor_one(t: Text) -> TestResult {
    let text = t.text();
    let out = scale_step_text(&text, 1.0);
    TestResult::check(out == text, format!("{text:?} -> {out:?}"))
}

/// One amount in a step, in any spelling ("1-1/2 tablespoons", "1½ cups", "0.5 oz"), reads as the
/// ingredient list reads the same amount scaled by the same factor.
#[ephyra::test(config = props(2000), gen = one_amounts())]
fn a_step_amount_reads_as_the_ingredient_list(a: OneAmount) -> TestResult {
    let (amount, unit) = scale_amount(a.value, a.unit, a.factor);
    let want = format!("Add {}{}", amount_label(amount, unit), a.follower);
    let got = scale_step_text(&a.text(), a.factor);
    TestResult::check(
        got == want,
        format!("{:?} x{}: {got:?}, want {want:?}", a.text(), a.factor),
    )
}

// ---------------------------------------------------------------- the Box (property 5)

/// Grams in an ounce and millilitres in a US teaspoon, by definition (NIST Handbook 44), and a
/// pinch as a sixteenth of a teaspoon (the US kitchen convention). Written here, not read from the
/// code under test, so a wrong factor there fails the property.
const G_PER_OZ: f64 = 28.349_523_125;
const ML_PER_TSP: f64 = 4.928_921_593_75;
const PINCH_IN_TSP: f64 = 1.0 / 16.0;

/// A use's slot in the Box (mass, volume, or its count unit) and its size there in grams,
/// millilitres or the count unit, from the unit alone.
fn slot_and_size(unit: Unit) -> (&'static str, f64) {
    match unit {
        Unit::G => ("mass", 1.0),
        Unit::Oz => ("mass", G_PER_OZ),
        Unit::Lb => ("mass", 16.0 * G_PER_OZ),
        Unit::Ml => ("volume", 1.0),
        Unit::Tsp => ("volume", ML_PER_TSP),
        Unit::Tbsp => ("volume", 3.0 * ML_PER_TSP),
        Unit::FlOz => ("volume", 6.0 * ML_PER_TSP),
        Unit::Cup => ("volume", 48.0 * ML_PER_TSP),
        Unit::Pinch => ("volume", PINCH_IN_TSP * ML_PER_TSP),
        Unit::Clove => ("clove", 1.0),
        Unit::Can => ("can", 1.0),
        Unit::Count | Unit::ToTaste => ("count", 1.0),
    }
}

/// One expected Box line: every use of one ingredient in one dimension (or count unit).
#[derive(Debug)]
struct Expected {
    id: String,
    slot: &'static str,
    /// The exact sum of the scaled uses, in grams, millilitres or the count unit.
    total: f64,
    units: Vec<Unit>,
}

/// The Box the module docs of `shopping::build` describe, from the uses alone: per ingredient and
/// dimension, the exact sum of every use scaled to the people (a pinch is not scaled), water
/// dropped, the neutral oils one ingredient, uses without an amount joining the ingredient's first
/// line or making a "to taste" one. Lines in order of first appearance.
fn expected_lines(p: &Picks) -> Vec<Expected> {
    let mut lines: Vec<Expected> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    let mut no_amount: BTreeSet<String> = BTreeSet::new();
    for pick in &p.picks {
        let scale = if pick.base_servings == 0 {
            1.0
        } else {
            f64::from(p.people) / f64::from(pick.base_servings)
        };
        for u in &pick.uses {
            if u.name == "Water" {
                continue;
            }
            let key = if picks::OILS.contains(&u.name) {
                "cooking oil".to_string()
            } else {
                normalise_name(u.name)
            };
            if !keys.contains(&key) {
                keys.push(key.clone());
            }
            let Some(amount) = u.amount.filter(|_| u.unit != Unit::ToTaste) else {
                no_amount.insert(key);
                continue;
            };
            let (slot, size) = slot_and_size(u.unit);
            let id = format!("{key}|{slot}");
            let s = if u.unit == Unit::Pinch { 1.0 } else { scale };
            let i = match lines.iter().position(|l| l.id == id) {
                Some(i) => i,
                None => {
                    lines.push(Expected {
                        id,
                        slot,
                        total: 0.0,
                        units: Vec::new(),
                    });
                    lines.len() - 1
                }
            };
            lines[i].total += amount * s * size;
            lines[i].units.push(u.unit);
        }
    }
    let mut out = Vec::new();
    for key in keys {
        let mut mine: Vec<Expected> = Vec::new();
        lines.retain_mut(|l| {
            if l.id.starts_with(&format!("{key}|")) {
                mine.push(Expected {
                    id: std::mem::take(&mut l.id),
                    slot: l.slot,
                    total: l.total,
                    units: std::mem::take(&mut l.units),
                });
                false
            } else {
                true
            }
        });
        if mine.is_empty() && no_amount.contains(&key) {
            mine.push(Expected {
                id: format!("{key}|to_taste"),
                slot: "to_taste",
                total: 0.0,
                units: Vec::new(),
            });
        }
        out.extend(mine);
    }
    out
}

/// The amount and unit a line should read: its exact total, rounded once on the ladder, entering
/// it in grams or millilitres when every use is metric (metric stays metric), pinches when every
/// use is a pinch, else at the bottom of the US ladder (ounces, teaspoons).
fn on_the_ladder(e: &Expected, got: Option<(f64, Unit)>) -> (Option<f64>, Unit) {
    let all = |unit: Unit| e.units.iter().all(|u| *u == unit);
    let start = match e.slot {
        "to_taste" => return (None, Unit::ToTaste),
        "mass" if all(Unit::G) => Unit::G,
        "mass" => Unit::Oz,
        "volume" if all(Unit::Ml) => Unit::Ml,
        "volume" if all(Unit::Pinch) => Unit::Pinch,
        "volume" => Unit::Tsp,
        "clove" => Unit::Clove,
        "can" => Unit::Can,
        _ => Unit::Count,
    };
    // Summed in another order and with other factors than the Box, the total can differ in its
    // last bits: either side of a float-noise tie is the ladder's reading.
    let exact = e.total / slot_and_size(start).1;
    let (amount, unit) = [1.0, 1.0 + 1e-12, 1.0 - 1e-12]
        .iter()
        .map(|nudge| kitchen_amount(exact * nudge, start))
        .find(|k| Some(*k) == got)
        .unwrap_or_else(|| kitchen_amount(exact, start));
    (Some(amount), unit)
}

/// Per ingredient and dimension, a Box line's amount is the sum of the Recipes' amounts scaled to
/// the Plan's people, rounded once on the ladder; mass never turns into volume (nor volume into
/// mass); every ingredient bought gets its lines, in order of first appearance, and water none.
#[ephyra::test(config = props(500), gen = picks())]
fn box_lines_are_the_exact_sums_on_the_ladder(p: Picks) -> TestResult {
    let week = build_box(
        "2026-W49".into(),
        p.people,
        &p.recipes(),
        &[],
        &BoxMarks::default(),
    );
    let want = expected_lines(&p);
    let got_ids: Vec<&str> = week.lines.iter().map(|l| l.id.as_str()).collect();
    let want_ids: Vec<&str> = want.iter().map(|e| e.id.as_str()).collect();
    if got_ids != want_ids {
        return TestResult::fail(format!("lines {got_ids:?}, want {want_ids:?}"));
    }
    classify(want.iter().any(|e| e.units.len() > 1), "merged uses");
    classify(
        want.iter()
            .any(|e| e.units.iter().any(|u| *u != e.units[0])),
        "mixed units",
    );
    for (line, e) in week.lines.iter().zip(&want) {
        let fam = family(line.unit);
        let right_dimension = match e.slot {
            "mass" => matches!(fam, Family::Weight(_)) || line.unit == Unit::G,
            "volume" => {
                matches!(fam, Family::Volume(_)) || matches!(line.unit, Unit::Ml | Unit::Pinch)
            }
            "to_taste" => line.unit == Unit::ToTaste,
            slot => slot_and_size(line.unit).0 == slot,
        };
        if !right_dimension {
            return TestResult::fail(format!("{}: {:?} {:?}", line.id, line.amount, line.unit));
        }
        let want = on_the_ladder(e, line.amount.map(|a| (a, line.unit)));
        if (line.amount, line.unit) != want {
            return TestResult::fail(format!(
                "{}: {:?} {:?}, want {want:?} (exact total {} in {:?})",
                line.id, line.amount, line.unit, e.total, e.units
            ));
        }
    }
    TestResult::Pass
}

// ---------------------------------------------------------------- names and weeks (property 6)

/// Cleaning a cleaned name changes nothing.
#[ephyra::test(config = props(2000), gen = names())]
fn clean_name_is_idempotent(n: Name) -> TestResult {
    let text = n.text();
    let once = clean_name(&text);
    let twice = clean_name(&once);
    classify(once != text.to_lowercase(), "cleaned");
    TestResult::check(once == twice, format!("{text:?} -> {once:?} -> {twice:?}"))
}

/// Normalising a normalised name changes nothing: a Box key is its own key.
#[ephyra::test(config = props(2000), gen = names())]
fn normalise_name_is_idempotent(n: Name) -> TestResult {
    let text = n.text();
    let once = normalise_name(&text);
    let twice = normalise_name(&once);
    TestResult::check(once == twice, format!("{text:?} -> {once:?} -> {twice:?}"))
}

/// A singular stays singular.
#[ephyra::test(config = props(2000), gen = phrases())]
fn singularise_is_idempotent(phrase: String) -> TestResult {
    let once = singularise(&phrase);
    let twice = singularise(&once);
    classify(once != phrase, "made singular");
    TestResult::check(
        once == twice,
        format!("{phrase:?} -> {once:?} -> {twice:?}"),
    )
}

/// The week a date is in starts on a Monday whose week is that week, within the 7 days before.
#[ephyra::test(config = props(2000), gen = dates())]
fn week_id_of_its_monday_is_the_week(date: chrono::NaiveDate) -> TestResult {
    let week = weeks::week_id(date);
    let monday = match weeks::monday(&week) {
        Ok(m) => m,
        Err(e) => return TestResult::fail(format!("{date}: {week} rejected: {e:?}")),
    };
    let back = weeks::week_id(monday);
    let days = (date - monday).num_days();
    TestResult::check(
        back == week && (0..7).contains(&days),
        format!("{date}: {week}, Monday {monday} is {back}, {days} days before"),
    )
}

/// Moving a week by `n` and back by `n` gives the same week.
#[ephyra::test(config = props(2000), gen = shifts())]
fn shift_there_and_back_is_the_same_week(s: Shift) -> TestResult {
    let week = weeks::week_id(s.date);
    let there = match weeks::shift(&week, s.n) {
        Ok(there) if weeks::parse(&there).is_ok() => there,
        // The domain is four-digit years: outside them `week_id` writes "998-W31" or "10003-W26",
        // which `monday` rejects (`weeks` only ever sees the weeks around today).
        _ => {
            classify(true, "out of four-digit years");
            return TestResult::Pass;
        }
    };
    let back = weeks::shift(&there, -s.n);
    TestResult::check(
        matches!(back.as_deref(), Ok(b) if b == week),
        format!("{week} by {}: {there}, back {back:?}", s.n),
    )
}
