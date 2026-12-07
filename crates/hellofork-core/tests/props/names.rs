//! Generated ingredient names as Agents and recipe sites write them, for `clean_name`,
//! `normalise_name` and `singularise`: size words, options ("or", "/", "and/or"), parentheticals,
//! comma notes, trailing notes ("to taste"), preparation pairs ("finely chopped"), hyphens, accents
//! and any case; and ISO weeks for `weeks`.

use std::ops::ControlFlow;

use chrono::NaiveDate;
use ephyra::Source;

const SIZES: &[&str] = &["large", "extra large", "jumbo", "medium", "small"];
const DESCRIBE: &[&str] = &[
    "fresh",
    "freshly",
    "boneless",
    "skinless",
    "red",
    "green",
    "ground",
    "extra-virgin",
    "low-sodium",
    "Crème",
    "baby",
];
const FOODS: &[&str] = &[
    "eggs",
    "chicken breasts",
    "tomatoes",
    "onion",
    "garlic",
    "olive oil",
    "bell pepper",
    "black beans",
    "jalapeño",
    "fraîche",
    "cheese",
    "anchovies",
    "radishes",
    "leaves",
    "asparagus",
    "hummus",
    "glass",
    "butter",
    "margarine",
    "wine vinegar",
    "balsamic vinegar",
    "sesame seeds",
];
const NOTES: &[&str] = &[
    ", minced",
    ", divided",
    ", chopped",
    " (about 2 cups)",
    " (15 oz)",
    " (or 1 tsp dried)",
    " to taste",
    " for garnish",
    " divided",
    " optional",
    " as needed",
    " finely chopped",
    " thinly sliced",
    " freshly squeezed",
];
const OPTIONS: &[&str] = &[" or ", "/", " and/or ", ", or ", " (or "];

/// A name in pieces, so a failing one shrinks by dropping pieces.
#[derive(Debug, Clone, PartialEq)]
pub struct Name {
    pub pieces: Vec<String>,
}

impl Name {
    pub fn text(&self) -> String {
        self.pieces.concat()
    }
}

fn food(g: &mut Source) -> String {
    let mut words = Vec::new();
    if g.bool_with(0.3) {
        words.push(g.pick(SIZES).to_string());
    }
    for _ in 0..g.int(0..=2usize) {
        words.push(g.pick(DESCRIBE).to_string());
    }
    words.push(g.pick(FOODS).to_string());
    words.join(" ")
}

fn cased(g: &mut Source, s: String) -> String {
    match g.int(0..=3u8) {
        0 => s.to_uppercase(),
        1 => {
            let mut c = s.chars();
            match c.next() {
                Some(f) => f.to_uppercase().chain(c).collect(),
                None => s,
            }
        }
        _ => s,
    }
}

pub fn name(g: &mut Source) -> Name {
    let mut pieces = Vec::new();
    if g.bool_with(0.15) {
        pieces.push(g.pick(&["2 ", "1 1/2 cups ", "a "]).to_string());
    }
    let f = food(g);
    pieces.push(cased(g, f));
    if g.bool_with(0.3) {
        let sep = *g.pick(OPTIONS);
        pieces.push(sep.to_string());
        let f = food(g);
        pieces.push(f);
        if sep == " (or " {
            pieces.push(")".into());
        }
    }
    for _ in 0..g.int(0..=2usize) {
        pieces.push(g.pick(NOTES).to_string());
    }
    if g.bool_with(0.1) {
        pieces.push(g.pick(&[" ", "  ", ".", "-", "*"]).to_string());
    }
    Name { pieces }
}

pub fn shrink_name(n: &Name, visit: &mut dyn FnMut(Name) -> ControlFlow<()>) -> ControlFlow<()> {
    if n.pieces.len() > 1 {
        for i in 0..n.pieces.len() {
            let mut pieces = n.pieces.clone();
            pieces.remove(i);
            visit(Name { pieces })?;
        }
    }
    ControlFlow::Continue(())
}

/// A phrase for `singularise`: words from [`FOODS`], or any letters.
pub fn phrase(g: &mut Source) -> String {
    if g.bool() {
        food(g)
    } else {
        let n = g.int(0..=12usize);
        (0..n)
            .map(|_| {
                *g.pick(&[
                    'a', 'e', 'i', 'o', 'u', 's', 'x', 'h', 'c', 'y', 'z', ' ', 'é',
                ])
            })
            .collect()
    }
}

// ---------------------------------------------------------------- weeks

/// A date whose ISO year has four digits (the form `weeks::monday` reads), 1000-01-04 to
/// 9998-12-31.
pub fn date(g: &mut Source) -> NaiveDate {
    let start = NaiveDate::from_ymd_opt(1000, 1, 4).expect("date");
    let end = NaiveDate::from_ymd_opt(9998, 12, 31).expect("date");
    let days = (end - start).num_days();
    // Half the time near today, where the app lives.
    let offset = if g.bool() {
        (NaiveDate::from_ymd_opt(2026, 12, 7).expect("date") - start).num_days()
            + g.int(-4000..=4000i64)
    } else {
        g.int(0..=days)
    };
    start + chrono::Duration::days(offset)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shift {
    pub date: NaiveDate,
    /// Weeks to move: up to ten years either way.
    pub n: i64,
}

pub fn shift(g: &mut Source) -> Shift {
    Shift {
        date: date(g),
        n: if g.bool() {
            g.int(-3..=3i64)
        } else {
            g.int(-520..=520i64)
        },
    }
}
