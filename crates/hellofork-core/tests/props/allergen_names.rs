//! Generated ingredient names for the allergen table (`hellofork_core::allergens`): a table phrase
//! written in any case and with accents, made plural, stuck inside a longer word, with `NEUTRAL`
//! words around it, or with a claim to be free from something; and names the table knows only part
//! of, or none of, with the Agent's own allergens.

use std::ops::ControlFlow;
use std::sync::LazyLock;

use ephyra::Source;
use hellofork_core::allergens::{NEUTRAL, TABLE, words};
use hellofork_core::types::Allergen;

/// One table phrase and the allergens the table gives it.
#[derive(Debug, Clone, PartialEq)]
pub struct Phrase {
    pub text: &'static str,
    pub allergens: &'static [Allergen],
}

fn phrase(g: &mut Source) -> Phrase {
    let (text, allergens) = *g.pick(TABLE);
    Phrase { text, allergens }
}

// ---------------------------------------------------------------- case and accents

/// How one letter of the phrase is written.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mark {
    Plain,
    Upper,
    /// With an accent the matcher folds ("é" for "e"); left plain where no accent exists.
    Accent,
    UpperAccent,
}

/// A phrase written letter by letter in any case and with accents, its words joined by `sep`.
#[derive(Debug, Clone, PartialEq)]
pub struct Styled {
    pub phrase: Phrase,
    pub marks: Vec<Mark>,
    pub sep: &'static str,
}

const SEPS: &[&str] = &[" ", "  ", "-", ", ", " / ", "\t"];

pub fn accented(c: char) -> char {
    match c {
        'a' => 'á',
        'c' => 'ç',
        'e' => 'é',
        'i' => 'î',
        'n' => 'ñ',
        'o' => 'ö',
        'u' => 'ü',
        other => other,
    }
}

impl Styled {
    pub fn name(&self) -> String {
        let joined = self
            .phrase
            .text
            .split(' ')
            .collect::<Vec<_>>()
            .join(self.sep);
        joined
            .chars()
            .zip(self.marks.iter().chain(std::iter::repeat(&Mark::Plain)))
            .map(|(c, mark)| match mark {
                Mark::Plain => c.to_string(),
                Mark::Upper => c.to_uppercase().collect(),
                Mark::Accent => accented(c).to_string(),
                Mark::UpperAccent => accented(c).to_uppercase().collect(),
            })
            .collect()
    }
}

pub fn styled(g: &mut Source) -> Styled {
    let phrase = phrase(g);
    let marks = phrase
        .text
        .chars()
        .map(|_| *g.pick(&[Mark::Plain, Mark::Upper, Mark::Accent, Mark::UpperAccent]))
        .collect();
    Styled {
        phrase,
        marks,
        sep: g.pick(SEPS),
    }
}

pub fn shrink_styled(
    s: &Styled,
    visit: &mut dyn FnMut(Styled) -> ControlFlow<()>,
) -> ControlFlow<()> {
    if s.sep != " " {
        visit(Styled {
            sep: " ",
            ..s.clone()
        })?;
    }
    for (i, mark) in s.marks.iter().enumerate() {
        if *mark != Mark::Plain {
            let mut marks = s.marks.clone();
            marks[i] = Mark::Plain;
            visit(Styled { marks, ..s.clone() })?;
        }
    }
    ControlFlow::Continue(())
}

// ---------------------------------------------------------------- plurals

/// The English plural of a phrase's last word, by the ordinary rules: "-y" after a consonant to
/// "-ies", "-s", "-x", "-z", "-ch", "-sh" and some "-o" words take "-es", "leaf" and "half" take
/// "-ves". Nouns that have no plural in a recipe (mass nouns ending in "-s": "hummus",
/// "couscous", "asparagus", "grits", "molasses", "brussels") are left as written.
pub fn plural(phrase: &str, o_es: bool) -> String {
    let (head, last) = match phrase.rfind(' ') {
        Some(i) => (&phrase[..=i], &phrase[i + 1..]),
        None => ("", phrase),
    };
    let vowel = |c: char| "aeiou".contains(c);
    let before_last = last.chars().rev().nth(1);
    let p = if MASS_NOUNS.contains(&last) {
        last.to_string()
    } else if let Some(stem) = last.strip_suffix("lf").or_else(|| last.strip_suffix("af")) {
        // leaf, half, loaf
        format!("{stem}{}ves", &last[stem.len()..last.len() - 1])
    } else if last.ends_with('y') && !before_last.is_some_and(vowel) {
        format!("{}ies", &last[..last.len() - 1])
    } else if ["s", "x", "z", "ch", "sh"]
        .iter()
        .any(|e| last.ends_with(e))
        || (last.ends_with('o') && o_es)
    {
        format!("{last}es")
    } else {
        format!("{last}s")
    };
    format!("{head}{p}")
}

const MASS_NOUNS: &[&str] = &[
    "hummus",
    "couscous",
    "asparagus",
    "grits",
    "molasses",
    "brussels",
];

#[derive(Debug, Clone, PartialEq)]
pub struct Plural {
    pub phrase: Phrase,
    /// "tomatoes" rather than "tomatos": both are written.
    pub o_es: bool,
}

impl Plural {
    pub fn name(&self) -> String {
        plural(self.phrase.text, self.o_es)
    }
}

pub fn plural_phrase(g: &mut Source) -> Plural {
    Plural {
        phrase: phrase(g),
        o_es: g.bool(),
    }
}

// ---------------------------------------------------------------- inside a longer word

const STARTS: &[&str] = &["gr", "wh", "x"];
const ENDINGS: &[&str] = &["plant", "meg", "less", "wood", "ing"];

/// A phrase with more letters stuck to its first word, its last one or both: "eggplant".
#[derive(Debug, Clone, PartialEq)]
pub struct Stuck {
    pub phrase: Phrase,
    pub start: &'static str,
    pub ending: &'static str,
}

impl Stuck {
    pub fn name(&self) -> String {
        format!("{}{}{}", self.start, self.phrase.text, self.ending)
    }
}

pub fn stuck(g: &mut Source) -> Stuck {
    let sides = g.int(0..=2u8);
    Stuck {
        phrase: phrase(g),
        start: if sides == 0 { "" } else { g.pick(STARTS) },
        ending: if sides == 1 { "" } else { g.pick(ENDINGS) },
    }
}

// ---------------------------------------------------------------- neutral words around

/// A phrase with `NEUTRAL` words (and numbers) before and after it, joined by `sep`.
#[derive(Debug, Clone, PartialEq)]
pub struct Padded {
    pub phrase: Phrase,
    pub before: Vec<&'static str>,
    pub after: Vec<&'static str>,
    pub sep: &'static str,
}

impl Padded {
    pub fn name(&self) -> String {
        self.before
            .iter()
            .copied()
            .chain([self.phrase.text])
            .chain(self.after.iter().copied())
            .collect::<Vec<_>>()
            .join(self.sep)
    }
}

const NUMBERS: &[&str] = &["2", "14", "1", "100"];

/// Neutral words that are also the first word of a longer table phrase ("green" of "green bean",
/// "sweet" of "sweet potato"), each with the phrases whose first word that phrase's second word is
/// ("bean" and "bean curd" after "green"). These are where a walk that takes the longest phrase
/// at each word can read a neutral word into a phrase and swallow the start of the next one, so
/// the generator puts them next to each other often.
static OVERLAPS: LazyLock<Vec<(&'static str, Vec<Phrase>)>> = LazyLock::new(|| {
    let mut out = Vec::new();
    for neutral in NEUTRAL {
        let mut next = Vec::new();
        for (text, _) in TABLE {
            let w = words(text);
            if w.len() >= 2 && w[0] == *neutral {
                for (p, allergens) in TABLE {
                    let pw = words(p);
                    if pw[0] == w[1] && !next.iter().any(|x: &Phrase| x.text == *p) {
                        next.push(Phrase { text: p, allergens });
                    }
                }
            }
        }
        if !next.is_empty() {
            out.push((*neutral, next));
        }
    }
    out
});

/// Whether the generator can put a neutral word right before a phrase it could swallow.
pub fn overlaps_exist() -> bool {
    !OVERLAPS.is_empty()
}

fn neutral_or_number(g: &mut Source) -> &'static str {
    if g.bool_with(0.15) {
        g.pick(NUMBERS)
    } else {
        g.pick(NEUTRAL)
    }
}

pub fn padded(g: &mut Source) -> Padded {
    let mut before: Vec<&'static str> = (0..g.int(0..=2usize))
        .map(|_| neutral_or_number(g))
        .collect();
    let phrase = if g.bool_with(0.4) {
        let (neutral, next) = g.pick(&OVERLAPS);
        before.push(neutral);
        g.pick(next).clone()
    } else {
        phrase(g)
    };
    let after = (0..g.int(0..=3usize))
        .map(|_| neutral_or_number(g))
        .collect();
    Padded {
        phrase,
        before,
        after,
        sep: g.pick(SEPS),
    }
}

pub fn shrink_padded(
    p: &Padded,
    visit: &mut dyn FnMut(Padded) -> ControlFlow<()>,
) -> ControlFlow<()> {
    for i in 0..p.before.len() {
        let mut before = p.before.clone();
        before.remove(i);
        visit(Padded {
            before,
            ..p.clone()
        })?;
    }
    for i in 0..p.after.len() {
        let mut after = p.after.clone();
        after.remove(i);
        visit(Padded { after, ..p.clone() })?;
    }
    if p.sep != " " {
        visit(Padded {
            sep: " ",
            ..p.clone()
        })?;
    }
    ControlFlow::Continue(())
}

// ---------------------------------------------------------------- the Agent's allergens

/// Words the table doesn't know: some describe ("creamy"), some name a food it has no entry for.
pub const UNKNOWN_WORDS: &[&str] = &[
    "creamy",
    "gochugaru",
    "teriyaki",
    "spicy",
    "homemade",
    "marinade",
    "dressing",
    "blend",
    "mix",
    "glaze",
    "seasoning",
    "crumble",
    "spread",
];

pub const ALLERGENS: [Allergen; 9] = [
    Allergen::Eggs,
    Allergen::Fish,
    Allergen::Milk,
    Allergen::Peanuts,
    Allergen::Sesame,
    Allergen::Shellfish,
    Allergen::Soy,
    Allergen::TreeNuts,
    Allergen::Wheat,
];

/// An ingredient name made of table phrases, unknown words and neutral words, and the allergens
/// the Agent said it contains.
#[derive(Debug, Clone, PartialEq)]
pub struct AgentSaid {
    pub words: Vec<&'static str>,
    pub agent: Vec<Allergen>,
}

impl AgentSaid {
    pub fn name(&self) -> String {
        self.words.join(" ")
    }
}

pub fn agent_said(g: &mut Source) -> AgentSaid {
    let n = g.int(1..=4usize);
    let words = (0..n)
        .map(|_| match g.int(0..=2u8) {
            0 => g.pick(TABLE).0,
            1 => *g.pick(UNKNOWN_WORDS),
            _ => *g.pick(NEUTRAL),
        })
        .collect();
    let agent = ALLERGENS
        .iter()
        .copied()
        .filter(|_| g.bool_with(0.3))
        .collect();
    AgentSaid { words, agent }
}

pub fn shrink_agent_said(
    a: &AgentSaid,
    visit: &mut dyn FnMut(AgentSaid) -> ControlFlow<()>,
) -> ControlFlow<()> {
    for i in 0..a.words.len() {
        if a.words.len() > 1 {
            let mut words = a.words.clone();
            words.remove(i);
            visit(AgentSaid { words, ..a.clone() })?;
        }
    }
    for i in 0..a.agent.len() {
        let mut agent = a.agent.clone();
        agent.remove(i);
        visit(AgentSaid { agent, ..a.clone() })?;
    }
    ControlFlow::Continue(())
}

// ---------------------------------------------------------------- "free from" claims

/// What a product's name can say about what it's made without, with the allergens that may clear. The last ones
/// may clear nothing.
pub const CLAIMS: &[(&str, &[Allergen])] = &[
    ("gluten-free", &[Allergen::Wheat]),
    ("dairy-free", &[Allergen::Milk]),
    ("vegan", &[Allergen::Eggs, Allergen::Milk]),
    ("milk-free", &[Allergen::Milk]),
    ("egg-free", &[Allergen::Eggs]),
    ("nut-free", &[Allergen::TreeNuts]),
    ("tree nut-free", &[Allergen::TreeNuts]),
    ("peanut-free", &[Allergen::Peanuts]),
    ("soy-free", &[Allergen::Soy]),
    ("sesame-free", &[Allergen::Sesame]),
    ("fish-free", &[Allergen::Fish]),
    ("shellfish-free", &[Allergen::Shellfish]),
    ("lactose-free", &[]),
    ("wheat-free", &[]),
    ("plant-based", &[]),
    ("non-dairy", &[]),
    ("fat-free", &[]),
    ("cage-free", &[]),
];

/// The claims of [`CLAIMS`] that may follow words describing the food ("fresh gluten-free pasta"). The others name
/// a food themselves, so a word before them may describe that one ("raw egg-free").
const AFTER_A_DESCRIPTION: usize = 3;

/// Words that describe a food. Some open a table phrase: "fresh pasta" has eggs, "pasta" none.
const DESCRIPTIONS: &[&str] = &["fresh", "green", "sweet", "dark", "organic", "2"];

/// What stands between two foods in one name. The app doesn't know the words "then" and "ish".
const JOINERS: &[&str] = &[
    " with ", " and ", " in ", " plus ", " or ", ", ", "; ", " (", " - ", " + ", " & ", " / ",
    " then ", " ish ",
];

/// A table phrase with one or two claims, in front of it or behind it, and what the Agent flagged.
#[derive(Debug, Clone, PartialEq)]
pub struct Claimed {
    pub described: Vec<&'static str>,
    pub claims: Vec<(&'static str, &'static [Allergen])>,
    pub in_front: bool,
    pub phrase: Phrase,
    pub agent: Vec<Allergen>,
}

impl Claimed {
    pub fn name(&self) -> String {
        let claims = self.claims.iter().map(|(said, _)| *said);
        let food = [self.phrase.text];
        let words = self.described.iter().copied();
        if self.in_front {
            words
                .chain(claims)
                .chain(food)
                .collect::<Vec<_>>()
                .join(" ")
        } else {
            words
                .chain(food)
                .chain(claims)
                .collect::<Vec<_>>()
                .join(" ")
        }
    }

    /// The same name without its claims.
    pub fn unclaimed(&self) -> String {
        Claimed {
            claims: vec![],
            ..self.clone()
        }
        .name()
    }

    /// Whether one of the claims may clear `a`.
    pub fn may_clear(&self, a: Allergen) -> bool {
        self.claims.iter().any(|(_, clears)| clears.contains(&a))
    }
}

pub fn claimed(g: &mut Source) -> Claimed {
    let claims: Vec<_> = (0..g.int(1..=2usize)).map(|_| *g.pick(CLAIMS)).collect();
    let described = if claims
        .iter()
        .all(|c| CLAIMS[..AFTER_A_DESCRIPTION].contains(c))
    {
        (0..g.int(0..=2usize))
            .map(|_| *g.pick(DESCRIPTIONS))
            .collect()
    } else {
        vec![]
    };
    // Half the time a food a claim can clear something from; any food the rest of the time.
    let clearable: Vec<Phrase> = TABLE
        .iter()
        .filter(|(_, has)| {
            claims
                .iter()
                .any(|(_, clears)| clears.iter().any(|a| has.contains(a)))
        })
        .map(|(text, allergens)| Phrase { text, allergens })
        .collect();
    let phrase = if !clearable.is_empty() && g.bool() {
        g.pick(&clearable).clone()
    } else {
        phrase(g)
    };
    Claimed {
        described,
        claims,
        in_front: g.bool_with(0.8),
        phrase,
        agent: ALLERGENS
            .iter()
            .copied()
            .filter(|_| g.bool_with(0.2))
            .collect(),
    }
}

pub fn shrink_claimed(
    c: &Claimed,
    visit: &mut dyn FnMut(Claimed) -> ControlFlow<()>,
) -> ControlFlow<()> {
    for i in 0..c.described.len() {
        let mut described = c.described.clone();
        described.remove(i);
        visit(Claimed {
            described,
            ..c.clone()
        })?;
    }
    for i in 0..c.claims.len() {
        if c.claims.len() > 1 {
            let mut claims = c.claims.clone();
            claims.remove(i);
            visit(Claimed {
                claims,
                ..c.clone()
            })?;
        }
    }
    for i in 0..c.agent.len() {
        let mut agent = c.agent.clone();
        agent.remove(i);
        visit(Claimed { agent, ..c.clone() })?;
    }
    ControlFlow::Continue(())
}

/// A food with its claims and another food in the same name, behind it or in front of it: "gluten-free pasta with
/// bread", "cheddar vegan burger".
#[derive(Debug, Clone, PartialEq)]
pub struct TwoFoods {
    pub claimed: Claimed,
    pub joiner: &'static str,
    pub other: Phrase,
    pub other_first: bool,
}

impl TwoFoods {
    pub fn name(&self) -> String {
        self.name_with(&self.claimed)
    }

    fn name_with(&self, claimed: &Claimed) -> String {
        let (claimed, joiner, other) = (claimed.name(), self.joiner, self.other.text);
        if self.other_first {
            format!("{other}{joiner}{claimed}")
        } else {
            format!("{claimed}{joiner}{other}")
        }
    }

    /// The same name with "some" for each claim. Leaving the claims out would bring the words around them together:
    /// "fresh pasta with bread" has eggs, "fresh gluten-free pasta with bread" doesn't say so.
    pub fn unclaimed(&self) -> String {
        let claims = &self.claimed.claims;
        self.name_with(&Claimed {
            claims: claims.iter().map(|(_, clears)| ("some", *clears)).collect(),
            ..self.claimed.clone()
        })
    }
}

pub fn two_foods(g: &mut Source) -> TwoFoods {
    let other_first = g.bool();
    TwoFoods {
        claimed: claimed(g),
        // Nothing between them only when the other is in front: behind, the two read as one product ("cashew cheese").
        joiner: if other_first && g.bool() {
            " "
        } else {
            g.pick(JOINERS)
        },
        other: phrase(g),
        other_first,
    }
}
