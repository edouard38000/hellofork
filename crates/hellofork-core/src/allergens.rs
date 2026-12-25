//! Allergens from ingredients (ticket #93): the core decides a Recipe's allergens from its ingredient names, the
//! same way every time, whatever the Agent said.
//!
//! [`TABLE`] maps ingredient names to the nine major US allergens ([`Allergen`]). It is written for this repo from
//! the FDA's public-domain allergen guidance (FALCPA 2004 and the FASTER Act 2021, which added sesame, and the
//! FDA's "Questions and Answers Regarding Food Allergens" guidance, edition 5, 2025, which lists the tree nuts and
//! drops coconut). No third-party allergen database is copied (Open Food Facts' taxonomy is ODbL).
//!
//! Matching ([`lookup`]): the name is lowercased, accents and punctuation dropped, each word made singular, then
//! every table phrase found in it counts, overlapping ones too, unless it lies inside a longer one found there:
//! "peanut butter" is peanuts (not milk), "almond flour" tree nuts (not wheat), "eggplant" no egg, and
//! "green bean curd" soy (#8). Words like "fresh", "ground" or "boneless"
//! ([`NEUTRAL`]) need no entry.
//!
//! A product can say it is free from something ([`CLAIMS`]): "gluten-free spaghetti" has no wheat, "vegan butter" no
//! milk. A claim clears the allergens it names and no other, and only in the name of one plain food. In any doubt the
//! warning stays, because a false alarm is a nuisance and a missed allergen can hurt someone:
//! - the claim stands in front of the food ("fresh gluten-free pasta"). Behind it ("soy sauce, gluten-free"), the
//!   shopping list drops it and asks for the ordinary product;
//! - the name holds nothing else: no comma, bracket or other mark, no "with" or "or" ([`JOINS`]), and no word the app
//!   doesn't know. "Gluten-free pasta with wheat beer" keeps its wheat, "vegan-ish butter" its milk;
//! - the food isn't the allergen itself ([`ITSELF`]): wheat starch, goat milk, "nut-free almonds";
//! - what the Agent flagged on such a product stays;
//! - someone who avoids wheat is told to check the label of a gluten-free product ([`wheat_claimed_away`]).
//!
//! [`derive`] applies it to a Recipe:
//! - an ingredient whose every word the table knows gets the table's answer, whatever the Agent said;
//! - one the table knows only part of ("Chicken teriyaki sauce") gets the table's answer plus the Agent's
//!   `contains`; one it doesn't know at all keeps the Agent's `contains`. The safe side: an allergen the Agent
//!   flagged on an ingredient the table can't vouch for is never dropped;
//! - the Recipe's `allergens` is the union of its ingredients' `contains`, the Agent's own list ignored.
//!
//! Lists come out deduplicated in alphabetical order of their JSON names (eggs, fish, milk, peanuts, sesame,
//! shellfish, soy, tree_nuts, wheat).

use std::collections::BTreeSet;
use std::ops::Range;
use std::sync::LazyLock;

use fancy_regex::Regex;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::shopping::units::re;
use crate::types::{Allergen, Ingredient, RecipeDraft};

use Allergen::{Eggs, Fish, Milk, Peanuts, Sesame, Shellfish, Soy, TreeNuts, Wheat};

/// No major allergen.
const NONE: &[Allergen] = &[];

/// Ingredient phrase → the major allergens it contains. A longer phrase wins over the words inside it.
/// Molluscs (clams, mussels, oysters, scallops, squid) count as shellfish: FALCPA names crustaceans only, but a
/// cook who avoids shellfish avoids these too, and erring towards a flag is the safe side.
pub const TABLE: &[(&str, &[Allergen])] = &[
    // ------------------------------------------------------------ Milk
    ("milk", &[Milk]),
    ("evaporated milk", &[Milk]),
    ("condensed milk", &[Milk]),
    ("powdered milk", &[Milk]),
    ("buttermilk", &[Milk]),
    ("butter", &[Milk]),
    ("ghee", &[Milk]),
    ("cream", &[Milk]),
    ("heavy cream", &[Milk]),
    ("whipping cream", &[Milk]),
    ("sour cream", &[Milk]),
    ("ice cream", &[Milk]),
    ("creme fraiche", &[Milk]),
    ("half and half", &[Milk]),
    ("cheese", &[Milk]),
    ("cream cheese", &[Milk]),
    ("cheddar", &[Milk]),
    ("parmesan", &[Milk]),
    ("parmigiano", &[Milk]),
    ("reggiano", &[Milk]),
    ("pecorino", &[Milk]),
    ("romano", &[Milk]),
    ("mozzarella", &[Milk]),
    ("burrata", &[Milk]),
    ("feta", &[Milk]),
    ("ricotta", &[Milk]),
    ("mascarpone", &[Milk]),
    ("gouda", &[Milk]),
    ("gruyere", &[Milk]),
    ("brie", &[Milk]),
    ("camembert", &[Milk]),
    ("provolone", &[Milk]),
    ("monterey jack", &[Milk]),
    ("pepper jack", &[Milk]),
    ("colby", &[Milk]),
    ("havarti", &[Milk]),
    ("fontina", &[Milk]),
    ("asiago", &[Milk]),
    ("cotija", &[Milk]),
    ("queso", &[Milk]),
    ("paneer", &[Milk]),
    ("halloumi", &[Milk]),
    ("swiss cheese", &[Milk]),
    ("blue cheese", &[Milk]),
    ("goat cheese", &[Milk]),
    ("cottage cheese", &[Milk]),
    ("yogurt", &[Milk]),
    ("yoghurt", &[Milk]),
    ("labneh", &[Milk]),
    ("kefir", &[Milk]),
    ("whey", &[Milk]),
    ("casein", &[Milk]),
    ("caseinate", &[Milk]),
    ("lactose", &[Milk]),
    ("lactalbumin", &[Milk]),
    ("curd", &[Milk]),
    ("custard", &[Milk]),
    ("tzatziki", &[Milk]),
    ("alfredo sauce", &[Milk]),
    ("chocolate", &[Milk]),
    ("milk chocolate", &[Milk]),
    // Look-alikes without milk.
    ("coconut milk", NONE),
    ("coconut cream", NONE),
    ("oat milk", NONE),
    ("rice milk", NONE),
    ("cream of tartar", NONE),
    ("butter lettuce", NONE),
    ("butternut squash", NONE),
    ("cocoa butter", NONE),
    ("apple butter", NONE),
    ("sunflower butter", NONE),
    ("sunflower seed butter", NONE),
    ("cocoa powder", NONE),
    ("lemon curd", &[Eggs, Milk]),
    // ------------------------------------------------------------ Eggs
    ("egg", &[Eggs]),
    ("egg yolk", &[Eggs]),
    ("egg white", &[Eggs]),
    ("mayonnaise", &[Eggs]),
    ("mayo", &[Eggs]),
    ("aioli", &[Eggs]),
    ("meringue", &[Eggs]),
    ("albumin", &[Eggs]),
    ("hollandaise", &[Eggs, Milk]),
    // ------------------------------------------------------------ Fish
    ("fish", &[Fish]),
    ("salmon", &[Fish]),
    ("tuna", &[Fish]),
    ("cod", &[Fish]),
    ("tilapia", &[Fish]),
    ("halibut", &[Fish]),
    ("trout", &[Fish]),
    ("bass", &[Fish]),
    ("catfish", &[Fish]),
    ("haddock", &[Fish]),
    ("pollock", &[Fish]),
    ("mahi", &[Fish]),
    ("snapper", &[Fish]),
    ("sardine", &[Fish]),
    ("anchovy", &[Fish]),
    ("mackerel", &[Fish]),
    ("swordfish", &[Fish]),
    ("flounder", &[Fish]),
    ("sole", &[Fish]),
    ("branzino", &[Fish]),
    ("barramundi", &[Fish]),
    ("arctic char", &[Fish]),
    ("bonito", &[Fish]),
    ("dashi", &[Fish]),
    ("fish sauce", &[Fish]),
    ("worcestershire", &[Fish]),
    ("worcestershire sauce", &[Fish]),
    ("caesar dressing", &[Eggs, Fish, Milk]),
    // ------------------------------------------------------------ Shellfish
    ("shellfish", &[Shellfish]),
    ("shrimp", &[Shellfish]),
    ("prawn", &[Shellfish]),
    ("crab", &[Shellfish]),
    ("lobster", &[Shellfish]),
    ("crawfish", &[Shellfish]),
    ("crayfish", &[Shellfish]),
    ("langoustine", &[Shellfish]),
    ("scallop", &[Shellfish]),
    ("clam", &[Shellfish]),
    ("mussel", &[Shellfish]),
    ("oyster", &[Shellfish]),
    ("squid", &[Shellfish]),
    ("calamari", &[Shellfish]),
    ("octopus", &[Shellfish]),
    // Most US oyster sauces are thickened with wheat flour.
    ("oyster sauce", &[Shellfish, Wheat]),
    ("oyster mushroom", NONE),
    // ------------------------------------------------------------ Tree nuts
    ("nut", &[TreeNuts]),
    ("almond", &[TreeNuts]),
    ("almond milk", &[TreeNuts]),
    ("almond cream", &[TreeNuts]),
    ("cashew milk", &[TreeNuts]),
    ("cashew cream", &[TreeNuts]),
    ("almond butter", &[TreeNuts]),
    ("almond flour", &[TreeNuts]),
    ("cashew", &[TreeNuts]),
    ("cashew butter", &[TreeNuts]),
    ("walnut", &[TreeNuts]),
    ("pecan", &[TreeNuts]),
    ("pistachio", &[TreeNuts]),
    ("hazelnut", &[TreeNuts]),
    ("filbert", &[TreeNuts]),
    ("macadamia", &[TreeNuts]),
    ("brazil nut", &[TreeNuts]),
    ("pine nut", &[TreeNuts]),
    ("pignoli", &[TreeNuts]),
    ("chestnut", &[TreeNuts]),
    ("praline", &[TreeNuts]),
    ("marzipan", &[TreeNuts]),
    ("pesto", &[Milk, TreeNuts]),
    ("water chestnut", NONE),
    ("chestnut mushroom", NONE),
    // FDA guidance edition 5 (2025) no longer lists coconut as a tree nut.
    ("coconut", NONE),
    ("coconut flour", NONE),
    // ------------------------------------------------------------ Peanuts
    ("peanut", &[Peanuts]),
    ("peanut butter", &[Peanuts]),
    ("peanut oil", &[Peanuts]),
    ("groundnut", &[Peanuts]),
    ("satay sauce", &[Peanuts, Soy]),
    // ------------------------------------------------------------ Wheat
    ("wheat", &[Wheat]),
    ("flour", &[Wheat]),
    ("bread", &[Wheat]),
    ("breadcrumb", &[Wheat]),
    ("bread crumb", &[Wheat]),
    ("panko", &[Wheat]),
    ("crouton", &[Milk, Wheat]),
    ("pasta", &[Wheat]),
    // Fresh pasta is made with eggs.
    ("fresh pasta", &[Eggs, Wheat]),
    ("fresh fettuccine", &[Eggs, Wheat]),
    ("fresh linguine", &[Eggs, Wheat]),
    ("fresh spaghetti", &[Eggs, Wheat]),
    ("spaghetti", &[Wheat]),
    ("linguine", &[Wheat]),
    ("fettuccine", &[Wheat]),
    ("penne", &[Wheat]),
    ("rigatoni", &[Wheat]),
    ("fusilli", &[Wheat]),
    ("farfalle", &[Wheat]),
    ("orecchiette", &[Wheat]),
    ("orzo", &[Wheat]),
    ("macaroni", &[Wheat]),
    ("lasagna", &[Wheat]),
    ("ravioli", &[Eggs, Milk, Wheat]),
    ("tortellini", &[Eggs, Milk, Wheat]),
    ("gnocchi", &[Eggs, Wheat]),
    ("couscous", &[Wheat]),
    ("bulgur", &[Wheat]),
    ("farro", &[Wheat]),
    ("semolina", &[Wheat]),
    ("durum", &[Wheat]),
    ("spelt", &[Wheat]),
    ("seitan", &[Wheat]),
    ("noodle", &[Wheat]),
    ("egg noodle", &[Eggs, Wheat]),
    ("udon", &[Wheat]),
    ("ramen", &[Wheat]),
    ("lo mein", &[Eggs, Wheat]),
    ("soba", &[Wheat]),
    ("tortilla", &[Wheat]),
    ("pita", &[Wheat]),
    ("naan", &[Milk, Wheat]),
    ("flatbread", &[Wheat]),
    ("bun", &[Wheat]),
    ("roll", &[Wheat]),
    ("baguette", &[Wheat]),
    ("ciabatta", &[Wheat]),
    ("sourdough", &[Wheat]),
    ("brioche", &[Eggs, Milk, Wheat]),
    ("cracker", &[Wheat]),
    ("biscuit", &[Milk, Wheat]),
    ("dough", &[Wheat]),
    ("pizza dough", &[Wheat]),
    ("pie crust", &[Milk, Wheat]),
    ("puff pastry", &[Milk, Wheat]),
    ("wonton wrapper", &[Wheat]),
    ("dumpling wrapper", &[Wheat]),
    ("gyoza wrapper", &[Wheat]),
    // Look-alikes without wheat.
    ("rice flour", NONE),
    ("corn flour", NONE),
    ("chickpea flour", NONE),
    ("rice noodle", NONE),
    ("glass noodle", NONE),
    ("cellophane noodle", NONE),
    ("corn tortilla", NONE),
    ("rice paper", NONE),
    ("buckwheat", NONE),
    ("cornbread", &[Eggs, Milk, Wheat]),
    // ------------------------------------------------------------ Soy
    ("soy", &[Soy]),
    ("soybean", &[Soy]),
    ("soy sauce", &[Soy, Wheat]),
    ("soy milk", &[Soy]),
    ("tamari", &[Soy]),
    ("tofu", &[Soy]),
    ("bean curd", &[Soy]),
    ("tempeh", &[Soy]),
    ("edamame", &[Soy]),
    ("miso", &[Soy]),
    ("natto", &[Soy]),
    ("teriyaki sauce", &[Soy, Wheat]),
    ("hoisin", &[Sesame, Soy, Wheat]),
    ("hoisin sauce", &[Sesame, Soy, Wheat]),
    ("gochujang", &[Soy, Wheat]),
    ("ponzu", &[Fish, Soy, Wheat]),
    // ------------------------------------------------------------ Sesame
    ("sesame", &[Sesame]),
    ("sesame seed", &[Sesame]),
    ("sesame oil", &[Sesame]),
    ("tahini", &[Sesame]),
    ("hummus", &[Sesame]),
    ("za atar", &[Sesame]),
    ("furikake", &[Fish, Sesame, Soy]),
    ("benne", &[Sesame]),
    // ------------------------------------------------------------ None of the nine
    // Proteins.
    ("chicken", NONE),
    ("beef", NONE),
    ("steak", NONE),
    ("sirloin", NONE),
    ("pork", NONE),
    ("pork chop", NONE),
    ("tenderloin", NONE),
    ("turkey", NONE),
    ("lamb", NONE),
    ("bacon", NONE),
    ("ham", NONE),
    ("prosciutto", NONE),
    ("duck", NONE),
    // Grains, starches and beans.
    ("rice", NONE),
    ("jasmine rice", NONE),
    ("basmati rice", NONE),
    ("arborio rice", NONE),
    ("wild rice", NONE),
    ("quinoa", NONE),
    ("oat", NONE),
    ("polenta", NONE),
    ("grits", NONE),
    ("cornmeal", NONE),
    ("cornstarch", NONE),
    ("corn starch", NONE),
    ("potato starch", NONE),
    ("bean", NONE),
    ("chickpea", NONE),
    ("garbanzo", NONE),
    ("lentil", NONE),
    ("pea", NONE),
    // Vegetables and fruit.
    ("onion", NONE),
    ("garlic", NONE),
    ("shallot", NONE),
    ("scallion", NONE),
    ("leek", NONE),
    ("ginger", NONE),
    ("carrot", NONE),
    ("celery", NONE),
    ("potato", NONE),
    ("sweet potato", NONE),
    ("yam", NONE),
    ("broccoli", NONE),
    ("broccolini", NONE),
    ("cauliflower", NONE),
    ("spinach", NONE),
    ("arugula", NONE),
    ("kale", NONE),
    ("chard", NONE),
    ("cabbage", NONE),
    ("bok choy", NONE),
    ("lettuce", NONE),
    ("romaine", NONE),
    ("tomato", NONE),
    ("tomatillo", NONE),
    ("pepper", NONE),
    ("bell pepper", NONE),
    ("jalapeno", NONE),
    ("poblano", NONE),
    ("serrano", NONE),
    ("chipotle", NONE),
    ("chile", NONE),
    ("chili", NONE),
    ("zucchini", NONE),
    ("squash", NONE),
    ("eggplant", NONE),
    ("mushroom", NONE),
    ("cremini", NONE),
    ("shiitake", NONE),
    ("portobello", NONE),
    ("cucumber", NONE),
    ("corn", NONE),
    ("green bean", NONE),
    ("butter bean", NONE),
    ("romano bean", NONE),
    ("snap pea", NONE),
    ("snow pea", NONE),
    ("asparagus", NONE),
    ("brussels sprout", NONE),
    ("radish", NONE),
    ("beet", NONE),
    ("fennel", NONE),
    ("avocado", NONE),
    ("olive", NONE),
    ("caper", NONE),
    ("lime", NONE),
    ("lemon", NONE),
    ("orange", NONE),
    ("apple", NONE),
    ("pear", NONE),
    ("mango", NONE),
    ("pineapple", NONE),
    ("peach", NONE),
    ("cranberry", NONE),
    ("raisin", NONE),
    ("date", NONE),
    // Herbs and spices.
    ("cilantro", NONE),
    ("parsley", NONE),
    ("basil", NONE),
    ("thyme", NONE),
    ("rosemary", NONE),
    ("oregano", NONE),
    ("sage", NONE),
    ("dill", NONE),
    ("mint", NONE),
    ("chive", NONE),
    ("bay leaf", NONE),
    ("tarragon", NONE),
    ("cumin", NONE),
    ("paprika", NONE),
    ("cinnamon", NONE),
    ("turmeric", NONE),
    ("coriander", NONE),
    ("cardamom", NONE),
    ("clove", NONE),
    ("nutmeg", NONE),
    ("allspice", NONE),
    ("cayenne", NONE),
    ("curry powder", NONE),
    ("garam masala", NONE),
    ("chili powder", NONE),
    ("red pepper flake", NONE),
    ("italian seasoning", NONE),
    ("salt", NONE),
    ("peppercorn", NONE),
    // Oils, vinegars, sweeteners and the rest.
    ("oil", NONE),
    ("olive oil", NONE),
    ("vegetable oil", NONE),
    ("canola oil", NONE),
    ("avocado oil", NONE),
    ("cooking spray", &[Soy]),
    ("vinegar", NONE),
    ("sugar", NONE),
    ("honey", NONE),
    ("maple syrup", NONE),
    ("agave", NONE),
    ("molasses", NONE),
    ("water", NONE),
    ("ketchup", NONE),
    ("mustard", NONE),
    ("dijon", NONE),
    ("salsa", NONE),
    ("sriracha", NONE),
    ("hot sauce", NONE),
    ("tomato paste", NONE),
    ("tomato sauce", NONE),
    ("baking soda", NONE),
    ("baking powder", NONE),
    ("yeast", NONE),
    ("vanilla", NONE),
    ("gelatin", NONE),
];

/// Words that describe an ingredient without changing what it is made of. They need no table entry: "Fresh
/// boneless skinless chicken breasts" is known from "chicken" alone.
pub const NEUTRAL: &[&str] = &[
    "a",
    "all",
    "an",
    "and",
    "baby",
    "black",
    "boneless",
    "breast",
    "brown",
    "bunch",
    "canned",
    "chopped",
    "coarse",
    "cooked",
    "crushed",
    "cube",
    "cut",
    "dark",
    "deveined",
    "diced",
    "drained",
    "dried",
    "dry",
    "extra",
    "fat",
    "fillet",
    "fine",
    "finely",
    "firm",
    "flake",
    "floret",
    "for",
    "fresh",
    "freshly",
    "frozen",
    "golden",
    "grated",
    "green",
    "ground",
    "half",
    "halved",
    "head",
    "hot",
    "into",
    "juice",
    "jumbo",
    "kosher",
    "large",
    "leaf",
    "lean",
    "light",
    "low",
    "medium",
    "mild",
    "minced",
    "of",
    "on",
    "or",
    "organic",
    "packed",
    "peeled",
    "piece",
    "plain",
    "powder",
    "purple",
    "purpose",
    "raw",
    "red",
    "reduced",
    "rinsed",
    "ripe",
    "roasted",
    "salted",
    "sea",
    "seed",
    "shredded",
    "silken",
    "skin",
    "skinless",
    "sliced",
    "small",
    "smoked",
    "sodium",
    "sprig",
    "stalk",
    "strip",
    "sweet",
    "the",
    "thick",
    "thigh",
    "thin",
    "toasted",
    "trimmed",
    "uncooked",
    "unsalted",
    "unsweetened",
    "virgin",
    "wedge",
    "white",
    "whole",
    "with",
    "yellow",
    "zest",
];

/// What a product can say it is free from: the words, the food they name if the table knows it, and the allergens
/// they clear. "Lactose-free" isn't one, because the milk protein is still there. Nor is "wheat-free", because the
/// app's wheat box stands for gluten too and rye bread is wheat-free, nor "plant-based" and "non-dairy", which are
/// also written on products with some milk in them.
const CLAIMS: &[(&str, &str, &[Allergen])] = &[
    ("gluten free", "", &[Wheat]),
    ("dairy free", "", &[Milk]),
    ("vegan", "", &[Eggs, Milk]),
    ("milk free", "milk", &[Milk]),
    ("egg free", "egg", &[Eggs]),
    ("nut free", "nut", &[TreeNuts]),
    ("tree nut free", "nut", &[TreeNuts]),
    ("peanut free", "peanut", &[Peanuts]),
    ("soy free", "soy", &[Soy]),
    ("sesame free", "sesame", &[Sesame]),
    ("fish free", "fish", &[Fish]),
    ("shellfish free", "shellfish", &[Shellfish]),
];

/// Words that join two foods or leave a choice, so the name isn't one plain food. Only the ones the table or
/// [`NEUTRAL`] know need naming here: a word neither knows ("but", "if", "regular") stops a claim by itself.
const JOINS: &[&str] = &["and", "for", "half", "into", "of", "on", "or", "with"];

/// Words the table doesn't know that may still stand in the name of a free-from product, because they only say its
/// shape, use or kind: "gluten-free burger buns", "vegan chocolate chips". A word missing here costs a false alarm.
/// They aren't [`NEUTRAL`], because without a claim the Agent's allergens have to count for them.
const PRODUCT_WORDS: &[&str] = &[
    "american",
    "bar",
    "blend",
    "burger",
    "chip",
    "chunk",
    "crumble",
    "dog",
    "elbow",
    "granola",
    "greek",
    "hamburger",
    "mini",
    "mix",
    "sandwich",
    "semisweet",
    "sheet",
    "shred",
    "slice",
    "slider",
    "spread",
    "stick",
    "whipped",
    "wrap",
];

/// Words of foods that are the allergen itself, so no claim clears it from them: "gluten-free" wheat starch still has
/// some gluten, goat milk is milk, and the whey of a "vegan" whey powder is the milk protein, only not from a cow. Only
/// the ones the table knows need naming here: "rye" or "sheep" stops a claim by itself.
const ITSELF: &[(Allergen, &[&str])] = &[
    (
        Wheat,
        &[
            "bulgur", "durum", "farro", "seitan", "semolina", "spelt", "wheat",
        ],
    ),
    (
        Milk,
        &[
            "casein",
            "caseinate",
            "ghee",
            "goat",
            "lactalbumin",
            "lactose",
            "whey",
        ],
    ),
    (Eggs, &["albumin"]),
    (Shellfish, &["oyster"]),
];

/// A name that is words and nothing else, with spaces or single hyphens between them.
static PLAIN_RE: LazyLock<Regex> = LazyLock::new(|| {
    re(r"^\s*[\p{L}\p{N}]+(?:(?:[^\S\n]+|[-\u{2010}\u{2011}])[\p{L}\p{N}]+)*\s*$")
});

/// [`TABLE`]'s phrases as normalised words, with their allergens.
static PHRASES: LazyLock<Vec<(Vec<String>, &'static [Allergen])>> = LazyLock::new(|| {
    TABLE
        .iter()
        .map(|(phrase, allergens)| (words(phrase), *allergens))
        .collect()
});

static NEUTRAL_WORDS: LazyLock<BTreeSet<String>> =
    LazyLock::new(|| NEUTRAL.iter().flat_map(|w| words(w)).collect());

/// Whether a word says nothing about allergens: a [`NEUTRAL`] word or a number.
fn is_neutral(w: &str) -> bool {
    NEUTRAL_WORDS.contains(w) || w.chars().all(|c| c.is_ascii_digit())
}

/// Every word of the table's phrases, normalised as [`words`] does. Not [`NEUTRAL`]'s: reading "ones" as "on" or
/// "as" as "a" would make a name [`Lookup::Known`] and drop the Agent's allergens.
static VOCABULARY: LazyLock<BTreeSet<String>> = LazyLock::new(|| {
    PHRASES
        .iter()
        .flat_map(|(p, _)| p.iter().cloned())
        .collect()
});

/// A name's words as [`lookup`] reads them: [`words`], except that a plural [`singular`] gets wrong is read as
/// the table word it is the plural of (#9). [`singular`] can't tell "brioches" (brioche) from "peaches" (peach),
/// or "bries" (brie) from "berries" (berry), and keeps "-us" words ("octopuses", "tofus") whole; the table can.
fn table_words(name: &str) -> Vec<String> {
    words_as_written(name)
        .iter()
        .map(|w| {
            let s = singular(w);
            if VOCABULARY.contains(&s) {
                return s;
            }
            // The word less its plural ending, "s" then "es", when that is a table word.
            [w.strip_suffix('s'), w.strip_suffix("es")]
                .into_iter()
                .flatten()
                .map(singular)
                .find(|c| VOCABULARY.contains(c))
                .unwrap_or(s)
        })
        .collect()
}

/// What the table knows about one ingredient name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lookup {
    /// Every word is a table phrase or a [`NEUTRAL`] word: these are its allergens (maybe none).
    Known(Vec<Allergen>),
    /// Some words are table phrases, some aren't: the allergens those phrases name, a floor, not the whole story.
    /// So is a product that says what it is free from, because the table can't know what it has instead.
    Partial(Vec<Allergen>),
    /// No word is a table phrase.
    Unknown,
}

/// The claims a name makes: where they are among its `words` ([`table_words`]), and the allergens they clear, each
/// with the food its claim names. Both empty when it makes none, or isn't the name of one plain food.
fn free_from(name: &str, words: &[String]) -> (Range<usize>, Vec<(&'static str, Allergen)>) {
    // Only words that say nothing about allergens may come first: "fresh gluten-free pasta", not "non-vegan butter".
    let start = words.iter().take_while(|w| is_neutral(w)).count();
    let after = words[start..].join(" ");
    let mut food = after.as_str();
    let mut claims = Vec::new();
    while let Some((claim, rest)) = CLAIMS.iter().find_map(|claim| {
        let rest = food.strip_prefix(claim.0)?.strip_prefix(' ')?;
        // A word before a claim that names a food can belong to that food: "raw egg-free" is free from raw egg.
        (start == 0 || claim.1.is_empty()).then_some((claim, rest))
    }) {
        claims.push(claim);
        food = rest;
    }
    let food: Vec<&str> = food.split(' ').collect();
    let known = |w: &&str| is_neutral(w) || VOCABULARY.contains(*w) || PRODUCT_WORDS.contains(w);
    if claims.is_empty()
        || !food.iter().all(known)
        || words.iter().any(|w| JOINS.contains(&w.as_str()))
        || !PLAIN_RE.is_match(&folded(name)).unwrap_or(false)
    {
        return Default::default();
    }
    let is_itself = |a: Allergen| {
        ITSELF
            .iter()
            .any(|(b, foods)| *b == a && food.iter().any(|w| foods.contains(w)))
    };
    let cleared = claims
        .iter()
        .flat_map(|(_, named, clears)| clears.iter().map(move |a| (*named, *a)))
        .filter(|(_, a)| !is_itself(*a))
        .collect();
    (start..words.len() - food.len(), cleared)
}

/// The table's answer for one ingredient name. Case-, plural- and accent-insensitive.
///
/// Every table phrase found in the name counts, even where two overlap ("green bean curd" is both "green bean"
/// and "bean curd", so it has soy), except one that lies inside a longer one found there ("butter" inside
/// "peanut butter" adds no milk). A word no counted phrase covers must be [`NEUTRAL`] or a number for the
/// answer to be [`Lookup::Known`]. What the name says it is free from is taken out before the phrases are looked for.
pub fn lookup(name: &str) -> Lookup {
    let mut tokens = table_words(name);
    let (claims, cleared) = free_from(name, &tokens);
    tokens.drain(claims.clone());
    // The longest phrase starting at each word, as (start, end, allergens).
    let at_each: Vec<(usize, usize, &[Allergen])> = (0..tokens.len())
        .filter_map(|i| {
            PHRASES
                .iter()
                .filter(|(p, _)| !p.is_empty() && tokens[i..].starts_with(p))
                .max_by_key(|(p, _)| p.len())
                .map(|(p, allergens)| (i, i + p.len(), *allergens))
        })
        .collect();
    // Drop a phrase lying inside one that starts earlier (one starting at the same word is shorter, already gone).
    let counted: Vec<_> = at_each
        .iter()
        .filter(|(s, e, _)| !at_each.iter().any(|(s2, e2, _)| s2 < s && e <= e2))
        .collect();
    let mut covered = vec![false; tokens.len()];
    let mut found: Vec<Allergen> = Vec::new();
    for (s, e, allergens) in &counted {
        covered[*s..*e].iter_mut().for_each(|c| *c = true);
        // Butter, mayonnaise and pasta are also made without milk, eggs or wheat. A food whose one allergen is
        // another (almonds, tofu, tahini) is that allergen, whatever its name says.
        let clears = |a: Allergen| {
            (matches!(a, Eggs | Milk | Wheat) || allergens.len() > 1)
                && cleared
                    .iter()
                    .any(|(named, b)| *b == a && !tokens[*s..*e].iter().any(|w| w == named))
        };
        found.extend(allergens.iter().filter(|a| !clears(**a)));
    }
    let matched = !counted.is_empty();
    let unexplained = !claims.is_empty()
        || tokens
            .iter()
            .zip(&covered)
            .any(|(t, &c)| !c && !is_neutral(t));
    let found = sorted(found);
    match (matched, unexplained) {
        (false, _) => Lookup::Unknown,
        (true, false) => Lookup::Known(found),
        (true, true) => Lookup::Partial(found),
    }
}

/// An ingredient's allergens: the table's answer when it knows the name, plus `agent`'s when it knows only part
/// of it or none of it. Sorted, no repeats.
pub fn ingredient_allergens(name: &str, agent: &[Allergen]) -> Vec<Allergen> {
    match lookup(name) {
        Lookup::Known(found) => found,
        Lookup::Partial(found) => sorted(found.into_iter().chain(agent.iter().copied())),
        Lookup::Unknown => sorted(agent.iter().copied()),
    }
}

/// Decides a draft's allergens: each ingredient's `contains` from [`ingredient_allergens`], then the Recipe's
/// `allergens` as their union. The Agent's recipe-level list is ignored.
pub fn derive(draft: &mut RecipeDraft) {
    for ing in &mut draft.ingredients {
        ing.contains = ingredient_allergens(&ing.name, &ing.contains);
    }
    draft.allergens = sorted(
        draft
            .ingredients
            .iter()
            .flat_map(|i| i.contains.iter().copied()),
    );
}

/// Whether an ingredient [`derive`] went over has no wheat only because its name claims so ("gluten-free pasta").
pub fn wheat_claimed_away(ing: &Ingredient) -> bool {
    let mut food = table_words(&ing.name);
    let (claims, _) = free_from(&ing.name, &food);
    food.drain(claims);
    !ing.contains.contains(&Wheat) && ingredient_allergens(&food.join(" "), &[]).contains(&Wheat)
}

fn json_name(a: Allergen) -> &'static str {
    match a {
        Milk => "milk",
        Eggs => "eggs",
        Fish => "fish",
        Shellfish => "shellfish",
        TreeNuts => "tree_nuts",
        Peanuts => "peanuts",
        Wheat => "wheat",
        Soy => "soy",
        Sesame => "sesame",
    }
}

/// Allergens without repeats, in alphabetical order of their JSON names ("soy" before "tree_nuts").
fn sorted(it: impl IntoIterator<Item = Allergen>) -> Vec<Allergen> {
    let mut v: Vec<Allergen> = it.into_iter().collect();
    v.sort_by_key(|a| json_name(*a));
    v.dedup();
    v
}

/// A name as normalised words: lowercase, accents folded ("crème" → "creme"), split on anything not a letter or
/// digit, each word made singular ([`singular`]).
pub fn words(s: &str) -> Vec<String> {
    words_as_written(s)
        .iter()
        .map(String::as_str)
        .map(singular)
        .collect()
}

/// [`words`] without making each word singular (ticket #148): how a step's verbs are read, so "lemon slices" or
/// "fries" are never the action "slice" or "fry".
pub fn words_as_written(s: &str) -> Vec<String> {
    folded(s)
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// Lowercase, without accents, however the accent is encoded ("ñ" is one character or an "n" and its tilde).
/// Not `shopping::fold_accents`: that one also reads "™" as "tm", which would hide the word it is stuck to.
fn folded(s: &str) -> String {
    s.to_lowercase()
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect()
}

/// Whether `text` names the food `phrase` (an entry of a never-use list, a taste) as whole words, however the two
/// are written: one or many ("tomato" in "Cherry tomatoes", "bay leaves" in "Bay leaf"), with or without accents
/// ("jalapeno" in "Jalapeño"), in any capitals. Never inside a longer word: "egg" isn't in "Eggplant", nor "ham" in
/// "Graham crackers". A "no" before the food is skipped ("no mushrooms").
pub fn mentions(text: &str, phrase: &str) -> bool {
    let mut food = readings(phrase);
    if food.first().is_some_and(|w| w.contains("no")) {
        food.remove(0);
    }
    !food.is_empty()
        && readings(text)
            .windows(food.len())
            .any(|at| at.iter().zip(&food).all(|(a, b)| !a.is_disjoint(b)))
}

/// Each word of `s`, in any alphabet, with every singular it may have: [`singular`]'s, and the word less "s" and
/// less "es", because [`singular`] alone reads "cookies" as "cooky" and "quiches" as "quich".
fn readings(s: &str) -> Vec<BTreeSet<String>> {
    folded(s)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| {
            let less = |end: &str| w.strip_suffix(end).filter(|stem| stem.len() >= 3);
            [Some(w), less("s"), less("es")]
                .into_iter()
                .flatten()
                .map(str::to_string)
                .chain([singular(w)])
                .collect()
        })
        .collect()
}

/// One word's singular, the same rule for table phrases and ingredient names (so it needs to be consistent, not
/// perfect): "anchovies" → "anchovy", "tomatoes" → "tomato", "radishes" → "radish", "eggs" → "egg"; "hummus",
/// "couscous", "asparagus" and "bass" stay as they are.
fn singular(w: &str) -> String {
    if w.len() <= 3 {
        return w.to_string();
    }
    match w {
        "leaves" => return "leaf".into(),
        "halves" => return "half".into(),
        "loaves" => return "loaf".into(),
        "chilies" | "chillies" | "chilis" => return "chili".into(),
        _ => {}
    }
    if let Some(stem) = w.strip_suffix("ies") {
        return format!("{stem}y");
    }
    for suffix in ["oes", "ches", "shes", "xes", "sses"] {
        if w.ends_with(suffix) {
            return w[..w.len() - 2].to_string();
        }
    }
    if w.ends_with("ss") || w.ends_with("us") || !w.ends_with('s') {
        return w.to_string();
    }
    w[..w.len() - 1].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(name: &str) -> Vec<Allergen> {
        match lookup(name) {
            Lookup::Known(a) => a,
            other => panic!("{name}: {other:?}"),
        }
    }

    #[test]
    fn singulars_are_consistent() {
        assert_eq!(
            words("Anchovies, Tomatoes & Radishes"),
            ["anchovy", "tomato", "radish"]
        );
        assert_eq!(
            words("Cheeses eggs hummus bass"),
            ["cheese", "egg", "hummus", "bass"]
        );
        assert_eq!(words("Crème fraîche"), ["creme", "fraiche"]);
    }

    #[test]
    fn the_longest_phrase_wins() {
        assert_eq!(known("Peanut butter"), vec![Peanuts]);
        assert_eq!(known("Almond flour"), vec![TreeNuts]);
        assert_eq!(known("Eggplant"), vec![]);
        assert_eq!(known("Coconut milk"), vec![]);
        assert_eq!(
            lookup("Creamy peanut butter"),
            Lookup::Partial(vec![Peanuts])
        );
        assert_eq!(lookup("Gochugaru"), Lookup::Unknown);
    }

    #[test]
    fn a_neutral_word_starting_a_phrase_does_not_hide_the_next_one() {
        // #8: "green" is neutral and starts "green bean", which used to swallow "bean curd" (soy).
        assert_eq!(known("Green bean curd"), vec![Soy]);
        assert_eq!(known("2 green bean curd, sliced"), vec![Soy]);
    }

    #[test]
    fn plural_table_phrases_keep_their_allergens() {
        // #9: these plurals used to be Unknown, losing every allergen.
        assert_eq!(known("Ponzus"), vec![Fish, Soy, Wheat]);
        assert_eq!(known("Brioches"), vec![Eggs, Milk, Wheat]);
        assert_eq!(known("Octopuses"), vec![Shellfish]);
        assert_eq!(known("Tofus"), vec![Soy]);
        assert_eq!(known("Bries"), vec![Milk]);
        assert_eq!(known("Creme fraiches"), vec![Milk]);
        // The ordinary rule still reads the rest.
        assert_eq!(known("Eggs"), vec![Eggs]);
        // A word is never stripped into a neutral one: "ones" is not "on", so the Agent's allergens stay.
        assert_eq!(lookup("Eggs, ones"), Lookup::Partial(vec![Eggs]));
    }

    #[test]
    fn a_food_is_mentioned_as_whole_words_only() {
        assert!(mentions("Pan-Seared Sea Bass", "sea bass"));
        assert!(mentions("Garlic Mushrooms & Rice", "mushroom"));
        assert!(!mentions("Porkless Stew", "pork"));
        assert!(!mentions("Sea Salt and Bass", "sea bass"));
        // Words the ordinary plural rule gets wrong, either way round.
        assert!(mentions("Chocolate chip cookie", "cookies"));
        assert!(mentions("Mini quiches", "quiche"));
        assert!(mentions("Baby octopuses", "octopus"));
        assert!(mentions("Coleslaw™ mix", "coleslaw"));
        assert!(!mentions("Salt", "no"));
        assert!(!mentions("Salt", " , "));
    }

    #[test]
    fn no_phrase_is_listed_twice() {
        let mut seen = BTreeSet::new();
        for (phrase, _) in TABLE {
            assert!(seen.insert(words(phrase)), "{phrase} is listed twice");
        }
    }

    #[test]
    fn every_table_phrase_finds_itself() {
        for (phrase, allergens) in TABLE {
            assert_eq!(known(phrase), sorted(allergens.iter().copied()), "{phrase}");
        }
    }
}
