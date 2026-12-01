//! Pictures (ticket #104): every ingredient's icon and every dish's picture, decided by the core from names alone,
//! with no photo and no network call. The screens draw them from the bundled icon set in `src/assets/icons/`
//! (a subset of Google's Noto Emoji, Apache-2.0, plus a few foods Noto has no emoji for, drawn for HelloFork in its
//! style; see the README there).
//!
//! - [`icon`]: an ingredient name → one icon. The name is read like the allergen table reads it
//!   (`crate::allergens::words`: lowercased, accents dropped, each word singular), taking the longest [`TABLE`]
//!   phrase at each word; the last phrase found wins, since English puts the thing last ("chicken broth" is a
//!   broth, "corn tortillas" are tortillas). A name the table doesn't know gets [`GENERIC`].
//! - [`dish`]: a card's title, subtitle and main protein → its [`DishPicture`]: the dish itself when the title
//!   names one ("tacos", "curry"; never a bare container like a bowl, see [`CONTAINERS`]), then its main protein and the sides named, flavours last, at most [`MAX_ICONS`];
//!   the background and rim take those ingredients' colours, and the arrangement's turn comes from a hash of the
//!   title and subtitle. Every icon is a food those words name: a [`LOOKALIKE`] (couscous drawn as rice) and
//!   the icons in [`NOT_ON_A_DISH`] (a jar, a shaker) never go on a dish.
//! - [`recipe_picture`]: the same for a full Recipe, which falls back to its own main ingredients (heaviest
//!   non-Pantry protein, vegetable, starch) when its words name no food. The store gives a card whose Recipe is
//!   written the Recipe's picture, so a card and its Recipe always match, and the same Recipe always draws the
//!   same picture.
//! - [`step_picture`] (ticket #148): a Step → its [`StepPicture`]: the tool or action the step names (read with
//!   [`ACTIONS`]: the step title first, then its text, the first one found winning), drawn largest, with up to
//!   [`MAX_STEP_INGREDIENTS`] of the step's own ingredients (Pantry items only when it has no other, ticket #154);
//!   the Recipe's Dish picture for a "Serve" step; the ingredients alone when no tool is named; nothing when neither
//!   is.

use std::collections::BTreeMap;

use crate::allergens::{words, words_as_written};
use crate::types::{
    DishPicture, Ingredient, Recipe, RecipeCard, RecipeDraft, Step, StepPicture, Unit,
};

/// The icon of an ingredient the table doesn't know: a jar.
pub const GENERIC: &str = "jar";
/// The picture of a dish whose title names nothing the table knows: an empty plate.
pub const PLATE: &str = "plate";
/// Icons on one dish picture, at most.
pub const MAX_ICONS: usize = 4;

/// What an icon stands for, which orders a dish picture's icons: the dish first, flavours last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    /// A whole dish ("taco", "soup"): drawn biggest when the title names it.
    Dish,
    Protein,
    /// Vegetables, grains, bread, fruit, cheese.
    Side,
    /// Garlic, herbs, citrus, spices, sauces and the like: on the plate only when there's room.
    Flavour,
    /// A cooking tool or the mark of an action (ticket #148): only ever on a Step picture, never a food.
    Tool,
}

/// Where a bundled icon's drawing comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// A Noto Emoji file, `emoji_u<codepoint>.svg` (Apache-2.0).
    Noto(&'static str),
    /// Drawn for HelloFork in Noto's style, for a food Noto has no emoji for (ticket #141: tofu, tempeh; ticket
    /// #154: green beans, oil, vinegar, yogurt, flour, scallions; ticket #158: zucchini, ground meat, sugar; ticket
    /// #164: yellow squash, butternut, pumpkin), or a cooking tool it has none for (ticket #148: oven, cutting
    /// board, whisk, grill).
    Drawn,
}

/// One bundled icon: its name (`src/assets/icons/<name>.svg`), where its drawing comes from, the colour a dish
/// picture takes from it, and its [`Role`].
pub struct Icon {
    pub name: &'static str,
    pub source: Source,
    pub colour: &'static str,
    pub role: Role,
}

const fn entry(name: &'static str, noto: &'static str, colour: &'static str, role: Role) -> Icon {
    Icon {
        name,
        source: Source::Noto(noto),
        colour,
        role,
    }
}

/// An icon drawn for HelloFork ([`Source::Drawn`]).
const fn drawn(name: &'static str, colour: &'static str, role: Role) -> Icon {
    Icon {
        name,
        source: Source::Drawn,
        colour,
        role,
    }
}

use Role::{Dish, Flavour, Protein, Side, Tool};

/// Every bundled icon. A test checks each has its file in `src/assets/icons/`, and each file is listed here.
pub const ICONS: &[Icon] = &[
    // ------------------------------------------------------------ Dishes
    entry("taco", "1f32e", "#f2b544", Dish),
    entry("burrito", "1f32f", "#e8c27a", Dish),
    entry("burger", "1f354", "#c9803c", Dish),
    entry("pizza", "1f355", "#e5553b", Dish),
    entry("soup", "1f372", "#d9733f", Dish),
    entry("curry", "1f35b", "#e0a030", Dish),
    entry("salad", "1f957", "#6fb04a", Dish),
    entry("stir_fry", "1f958", "#d98a3a", Dish),
    entry("sandwich", "1f96a", "#e3b26a", Dish),
    entry("dumpling", "1f95f", "#e9d7b4", Dish),
    entry("kebab", "1f959", "#c98a4b", Dish),
    entry("fries", "1f35f", "#f2c14e", Dish),
    entry("sushi", "1f363", "#f08a6c", Dish),
    entry("plate", "1f37d", "#b9c4cc", Dish),
    // ------------------------------------------------------------ Proteins
    entry("chicken", "1f357", "#d8924a", Protein),
    entry("beef", "1f969", "#c2463c", Protein),
    entry("meat", "1f356", "#b5603d", Protein),
    // ticket #158: ground meat as a tray of mince, not a whole cut or a leg.
    drawn("ground_meat", "#c8534a", Protein),
    entry("bacon", "1f953", "#d0574a", Protein),
    entry("sausage", "1f32d", "#c66a3e", Protein),
    entry("fish", "1f41f", "#5b9bd5", Protein),
    entry("shrimp", "1f990", "#f08a5d", Protein),
    entry("crab", "1f980", "#e2553e", Protein),
    entry("egg", "1f95a", "#f3d58a", Protein),
    entry("fried_egg", "1f373", "#f5c542", Protein),
    entry("beans", "1fad8", "#b5653f", Protein),
    // ticket #141: tofu and tempeh as themselves, not beans.
    drawn("tofu", "#c9b07a", Protein),
    drawn("tempeh", "#c99a52", Protein),
    // ------------------------------------------------------------ Sides
    entry("cheese", "1f9c0", "#f4c542", Side),
    entry("rice", "1f35a", "#e9e4d4", Side),
    entry("pasta", "1f35d", "#e8b04a", Side),
    entry("noodles", "1f35c", "#e9b25c", Side),
    entry("bread", "1f35e", "#d39a55", Side),
    entry("flatbread", "1fad3", "#e2b878", Side),
    entry("potato", "1f954", "#c7955b", Side),
    entry("sweet_potato", "1f360", "#c85e4a", Side),
    entry("carrot", "1f955", "#ef7d2f", Side),
    entry("broccoli", "1f966", "#4f9a3a", Side),
    // ticket #154: Noto's broccoli recoloured cream, so a cauliflower is no longer green.
    entry("cauliflower", "1f966", "#e8dcb8", Side),
    entry("tomato", "1f345", "#e2412f", Side),
    entry("cucumber", "1f952", "#6aa84f", Side),
    // ticket #158: a zucchini as itself, not a cucumber.
    drawn("zucchini", "#2e6b2a", Side),
    // ticket #164: yellow squash, butternut and pumpkin as themselves, not a sweet potato.
    drawn("yellow_squash", "#f2b90f", Side),
    drawn("butternut_squash", "#e9b464", Side),
    drawn("pumpkin", "#f48a1f", Side),
    entry("bell_pepper", "1fad1", "#4caf50", Side),
    // ticket #158: Noto's bell pepper recoloured, so a red, yellow or orange pepper is no longer green.
    entry("red_bell_pepper", "1fad1", "#e53935", Side),
    entry("yellow_bell_pepper", "1fad1", "#fdd835", Side),
    entry("orange_bell_pepper", "1fad1", "#fb8c00", Side),
    entry("leafy_greens", "1f96c", "#63a844", Side),
    entry("peas", "1fadb", "#7cb342", Side),
    // ticket #154: green beans as themselves, not pea pods.
    drawn("green_beans", "#6fa83a", Side),
    entry("corn", "1f33d", "#f2c230", Side),
    entry("mushroom", "1f344_200d_1f7eb", "#a47551", Side),
    entry("eggplant", "1f346", "#7b4f9d", Side),
    entry("avocado", "1f951", "#8bbf4b", Side),
    entry("olive", "1fad2", "#7c8c3a", Side),
    entry("onion", "1f9c5", "#c58ab0", Side),
    // ticket #154: green onions as a green bunch, not a brown bulb.
    drawn("scallions", "#66bb6a", Side),
    entry("apple", "1f34e", "#d9402f", Side),
    entry("green_apple", "1f34f", "#87c244", Side),
    entry("pear", "1f350", "#b9c94a", Side),
    entry("orange", "1f34a", "#f39a2b", Side),
    entry("pineapple", "1f34d", "#f2c94c", Side),
    entry("mango", "1f96d", "#f6a93b", Side),
    entry("peach", "1f351", "#f4a27a", Side),
    entry("strawberry", "1f353", "#e23e4f", Side),
    entry("blueberries", "1fad0", "#4a5fb5", Side),
    entry("grapes", "1f347", "#8c4f9f", Side),
    entry("banana", "1f34c", "#f5d547", Side),
    entry("coconut", "1f965", "#8d6748", Side),
    entry("cherries", "1f352", "#c62f3a", Side),
    entry("milk", "1f95b", "#e8eef2", Side),
    // ticket #154: a pot of yogurt, not a glass of milk.
    drawn("yogurt", "#64b5f6", Side),
    // ------------------------------------------------------------ Flavours
    entry("garlic", "1f9c4", "#e9e0cf", Flavour),
    entry("ginger", "1fada", "#d6a55c", Flavour),
    entry("herbs", "1f33f", "#5fa04e", Flavour),
    entry("chili", "1f336", "#d83a2e", Flavour),
    entry("lemon", "1f34b", "#f5d33f", Flavour),
    entry("lime", "1f34b_200d_1f7e9", "#8cc63f", Flavour),
    entry("butter", "1f9c8", "#f6dc7c", Flavour),
    entry("honey", "1f36f", "#e8a83a", Flavour),
    entry("nuts", "1f95c", "#c99a5b", Flavour),
    entry("grain", "1f33e", "#d9b860", Flavour),
    // ticket #154: a bag of flour, not a sheaf of wheat (cornstarch is no wheat).
    drawn("flour", "#d9bc8f", Flavour),
    entry("spice", "1f9c2", "#c9c3bb", Flavour),
    // ticket #158: a bowl of sugar with sugar cubes, not the salt shaker.
    drawn("sugar", "#f48fb1", Flavour),
    entry("sauce", "1fad7", "#a9773f", Flavour),
    // ticket #154: a bottle of oil and a cruet of vinegar, not a pouring sauce.
    drawn("oil", "#e9b92c", Flavour),
    drawn("vinegar", "#d9963f", Flavour),
    entry("water", "1f4a7", "#5ab0e6", Flavour),
    entry("jar", "1fad9", "#b8c6cc", Flavour),
    // ------------------------------------------------------------ Tools and actions (ticket #148: Step pictures)
    // The frying pan is Noto's pan with its egg taken out, the pot Noto's pot of food with water in it instead.
    entry("frying_pan", "1f373", "#6c6d6f", Tool),
    entry("pot", "1f372", "#6a6e70", Tool),
    entry("bowl", "1f963", "#64b5f6", Tool),
    entry("knife", "1f52a", "#b0b0b0", Tool),
    entry("spoon", "1f944", "#bdbdbd", Tool),
    entry("fire", "1f525", "#ff7043", Tool),
    entry("steam", "1f4a8", "#b3e0f2", Tool),
    entry("timer", "23f2", "#b2dfe6", Tool),
    drawn("oven", "#dadce0", Tool),
    drawn("cutting_board", "#dda263", Tool),
    drawn("whisk", "#90a4ae", Tool),
    drawn("grill", "#37474f", Tool),
];

/// Ingredient and dish phrases → icon names. A longer phrase wins over the words inside it ("peanut butter" is
/// nuts, "sweet potato" a sweet potato). Phrases are read with [`words`], so "Tomatoes" matches "tomato".
pub const TABLE: &[(&str, &str)] = &[
    // ------------------------------------------------------------ Dishes
    ("taco", "taco"),
    ("burrito", "burrito"),
    ("quesadilla", "burrito"),
    ("enchilada", "burrito"),
    ("wrap", "burrito"),
    ("burger", "burger"),
    ("pizza", "pizza"),
    ("flatbread pizza", "pizza"),
    ("soup", "soup"),
    ("stew", "soup"),
    ("chowder", "soup"),
    ("chili con carne", "soup"),
    ("curry", "curry"),
    ("salad", "salad"),
    ("slaw", "leafy_greens"),
    ("stir fry", "stir_fry"),
    ("skillet", "stir_fry"),
    ("paella", "stir_fry"),
    ("sandwich", "sandwich"),
    ("panini", "sandwich"),
    ("melt", "sandwich"),
    ("dumpling", "dumpling"),
    ("potsticker", "dumpling"),
    ("kebab", "kebab"),
    ("kabob", "kebab"),
    ("kofta", "kebab"),
    ("gyro", "kebab"),
    ("shawarma", "kebab"),
    ("souvlaki", "kebab"),
    ("fry", "fries"),
    ("french fry", "fries"),
    ("sushi", "sushi"),
    ("poke", "sushi"),
    // ------------------------------------------------------------ Proteins
    ("chicken", "chicken"),
    ("turkey", "chicken"),
    ("duck", "chicken"),
    ("poultry", "chicken"),
    ("beef", "beef"),
    ("steak", "beef"),
    ("sirloin", "beef"),
    ("ribeye", "beef"),
    ("brisket", "beef"),
    ("bulgogi", "beef"),
    ("pork", "meat"),
    ("lamb", "meat"),
    ("meatball", "meat"),
    ("veal", "meat"),
    ("carnita", "meat"),
    // ticket #158: ground meat is mince, whatever animal it comes from ("ground turkey" is no poultry leg). "Beef,
    // Ground" is how a store names it.
    ("ground meat", "ground_meat"),
    ("ground beef", "ground_meat"),
    ("ground turkey", "ground_meat"),
    ("ground pork", "ground_meat"),
    ("ground chicken", "ground_meat"),
    ("ground lamb", "ground_meat"),
    ("ground veal", "ground_meat"),
    ("ground bison", "ground_meat"),
    ("beef ground", "ground_meat"),
    ("turkey ground", "ground_meat"),
    ("pork ground", "ground_meat"),
    ("chicken ground", "ground_meat"),
    ("minced meat", "ground_meat"),
    ("minced beef", "ground_meat"),
    ("minced pork", "ground_meat"),
    ("minced lamb", "ground_meat"),
    ("minced turkey", "ground_meat"),
    ("minced chicken", "ground_meat"),
    ("beef mince", "ground_meat"),
    ("pork mince", "ground_meat"),
    ("lamb mince", "ground_meat"),
    ("turkey mince", "ground_meat"),
    ("chicken mince", "ground_meat"),
    ("bacon", "bacon"),
    ("pancetta", "bacon"),
    ("prosciutto", "bacon"),
    ("ham", "bacon"),
    ("chorizo", "sausage"),
    ("sausage", "sausage"),
    ("bratwurst", "sausage"),
    ("hot dog", "sausage"),
    ("fish", "fish"),
    ("salmon", "fish"),
    ("cod", "fish"),
    ("tilapia", "fish"),
    ("tuna", "fish"),
    ("halibut", "fish"),
    ("trout", "fish"),
    ("haddock", "fish"),
    ("mahi", "fish"),
    ("snapper", "fish"),
    ("sea bass", "fish"),
    ("catfish", "fish"),
    ("anchovy", "fish"),
    ("sardine", "fish"),
    ("shrimp", "shrimp"),
    ("prawn", "shrimp"),
    ("scallop", "shrimp"),
    ("crab", "crab"),
    ("lobster", "crab"),
    ("mussel", "crab"),
    ("clam", "crab"),
    ("egg", "egg"),
    ("fried egg", "fried_egg"),
    ("baked egg", "egg"),
    ("shakshuka", "egg"),
    ("bean", "beans"),
    ("chickpea", "beans"),
    ("garbanzo", "beans"),
    ("lentil", "beans"),
    ("tofu", "tofu"),
    ("tempeh", "tempeh"),
    ("edamame", "beans"),
    ("hummus", "beans"),
    ("falafel", "beans"),
    // ------------------------------------------------------------ Dairy
    ("cheese", "cheese"),
    ("cheesy", "cheese"),
    ("cheddar", "cheese"),
    ("parmesan", "cheese"),
    ("mozzarella", "cheese"),
    ("feta", "cheese"),
    ("halloumi", "cheese"),
    ("ricotta", "cheese"),
    ("goat cheese", "cheese"),
    ("monterey jack", "cheese"),
    ("pecorino", "cheese"),
    ("gruyere", "cheese"),
    ("brie", "cheese"),
    ("paneer", "cheese"),
    ("queso", "cheese"),
    ("burrata", "cheese"),
    ("milk", "milk"),
    ("cream", "milk"),
    ("sour cream", "yogurt"),
    ("crema", "yogurt"),
    ("yogurt", "yogurt"),
    ("buttermilk", "milk"),
    ("creme fraiche", "yogurt"),
    ("half and half", "milk"),
    ("tzatziki", "yogurt"),
    ("raita", "yogurt"),
    ("coconut milk", "milk"),
    ("butter", "butter"),
    ("ghee", "butter"),
    // ------------------------------------------------------------ Grains and bread
    ("rice", "rice"),
    ("risotto", "rice"),
    ("quinoa", "rice"),
    ("couscous", "rice"),
    ("farro", "rice"),
    ("barley", "rice"),
    ("bulgur", "rice"),
    ("polenta", "corn"),
    ("grits", "corn"),
    ("pasta", "pasta"),
    ("spaghetti", "pasta"),
    ("linguine", "pasta"),
    ("fettuccine", "pasta"),
    ("penne", "pasta"),
    ("rigatoni", "pasta"),
    ("orzo", "pasta"),
    ("macaroni", "pasta"),
    ("gnocchi", "pasta"),
    ("tortellini", "pasta"),
    ("ravioli", "pasta"),
    ("lasagna", "pasta"),
    ("marinara pasta", "pasta"),
    ("noodle", "noodles"),
    ("ramen", "noodles"),
    ("udon", "noodles"),
    ("soba", "noodles"),
    ("lo mein", "noodles"),
    ("pad thai", "noodles"),
    ("vermicelli", "noodles"),
    ("bread", "bread"),
    ("sourdough", "bread"),
    ("toast", "bread"),
    ("bun", "bread"),
    ("roll", "bread"),
    ("ciabatta", "bread"),
    ("baguette", "bread"),
    ("brioche", "bread"),
    ("crouton", "bread"),
    ("breadcrumb", "bread"),
    ("panko", "bread"),
    ("bread crumb", "bread"),
    ("tortilla", "flatbread"),
    ("pita", "flatbread"),
    ("pita bread", "flatbread"),
    ("naan", "flatbread"),
    ("flatbread", "flatbread"),
    ("lavash", "flatbread"),
    ("tostada", "flatbread"),
    ("flour", "flour"),
    ("cornstarch", "flour"),
    ("rice flour", "flour"),
    ("corn starch", "flour"),
    ("oat", "grain"),
    ("cornmeal", "grain"),
    ("whole grain", "grain"),
    // ------------------------------------------------------------ Vegetables
    ("potato", "potato"),
    ("hash brown", "potato"),
    ("sweet potato", "sweet_potato"),
    ("yam", "sweet_potato"),
    ("carrot", "carrot"),
    ("broccoli", "broccoli"),
    ("broccolini", "broccoli"),
    ("cauliflower", "cauliflower"),
    ("cauliflower rice", "cauliflower"),
    ("brussels sprout", "broccoli"),
    ("tomato", "tomato"),
    ("tomato paste", "tomato"),
    ("tomato sauce", "tomato"),
    ("marinara", "tomato"),
    ("pico de gallo", "tomato"),
    ("salsa", "tomato"),
    ("cucumber", "cucumber"),
    ("pickle", "cucumber"),
    ("zucchini", "zucchini"),
    ("zucchini squash", "zucchini"),
    ("courgette", "zucchini"),
    ("bellpepper", "bell_pepper"),
    ("bell pepper", "bell_pepper"),
    // ticket #158: a red, yellow or orange pepper in its own colour. "Red peppers" read as "red bellpepper"
    // ([`tokens`]); "red pepper flakes" and "crushed red pepper" stay the spice (below).
    ("red bell pepper", "red_bell_pepper"),
    ("red bellpepper", "red_bell_pepper"),
    ("red pepper", "red_bell_pepper"),
    ("yellow bell pepper", "yellow_bell_pepper"),
    ("yellow bellpepper", "yellow_bell_pepper"),
    ("yellow pepper", "yellow_bell_pepper"),
    ("orange bell pepper", "orange_bell_pepper"),
    ("orange bellpepper", "orange_bell_pepper"),
    ("orange pepper", "orange_bell_pepper"),
    // A store's "Bell Peppers, Red".
    ("bell pepper red", "red_bell_pepper"),
    ("bell pepper yellow", "yellow_bell_pepper"),
    ("bell pepper orange", "orange_bell_pepper"),
    ("poblano", "bell_pepper"),
    ("spinach", "leafy_greens"),
    ("kale", "leafy_greens"),
    ("cabbage", "leafy_greens"),
    ("lettuce", "leafy_greens"),
    ("romaine", "leafy_greens"),
    ("arugula", "leafy_greens"),
    ("chard", "leafy_greens"),
    ("collard", "leafy_greens"),
    ("bok choy", "leafy_greens"),
    ("greens", "leafy_greens"),
    ("mixed green", "leafy_greens"),
    ("kimchi", "leafy_greens"),
    ("pea", "peas"),
    ("snap pea", "peas"),
    ("snow pea", "peas"),
    ("green bean", "green_beans"),
    ("string bean", "green_beans"),
    ("haricot vert", "green_beans"),
    ("asparagus", "peas"),
    ("okra", "peas"),
    ("corn", "corn"),
    ("mushroom", "mushroom"),
    ("cremini", "mushroom"),
    ("shiitake", "mushroom"),
    ("portobello", "mushroom"),
    ("eggplant", "eggplant"),
    ("aubergine", "eggplant"),
    ("avocado", "avocado"),
    ("guacamole", "avocado"),
    ("olive", "olive"),
    ("caper", "olive"),
    ("onion", "onion"),
    ("shallot", "onion"),
    ("scallion", "scallions"),
    ("green onion", "scallions"),
    ("spring onion", "scallions"),
    ("leek", "scallions"),
    ("chive", "scallions"),
    ("celery", "cucumber"),
    ("radish", "jar"),
    ("beet", "jar"),
    // ticket #164: each squash as itself. A bare "squash" (acorn, spaghetti, kabocha) draws as a butternut, a
    // lookalike; "zucchini squash" stays the zucchini (above).
    ("yellow squash", "yellow_squash"),
    ("summer squash", "yellow_squash"),
    ("yellow summer squash", "yellow_squash"),
    ("crookneck", "yellow_squash"),
    ("crookneck squash", "yellow_squash"),
    ("squash", "butternut_squash"),
    ("butternut", "butternut_squash"),
    ("butternut squash", "butternut_squash"),
    // Not the pasta.
    ("spaghetti squash", "butternut_squash"),
    // A store's "Squash, Yellow".
    ("squash yellow", "yellow_squash"),
    ("squash summer", "yellow_squash"),
    ("squash butternut", "butternut_squash"),
    ("kabocha", "butternut_squash"),
    ("delicata", "butternut_squash"),
    ("pumpkin", "pumpkin"),
    // A garnish or a spice, not a pumpkin on the plate.
    ("pumpkin seed", "spice"),
    ("pumpkin spice", "spice"),
    ("pumpkin pie spice", "spice"),
    ("pepita", "spice"),
    // ------------------------------------------------------------ Fruit
    ("apple", "apple"),
    ("green apple", "green_apple"),
    ("granny smith", "green_apple"),
    ("granny smith apple", "green_apple"),
    ("pear", "pear"),
    ("orange", "orange"),
    ("clementine", "orange"),
    ("pineapple", "pineapple"),
    ("mango", "mango"),
    ("peach", "peach"),
    ("apricot", "peach"),
    ("strawberry", "strawberry"),
    ("raspberry", "strawberry"),
    ("cranberry", "cherries"),
    ("blueberry", "blueberries"),
    ("grape", "grapes"),
    ("raisin", "grapes"),
    ("banana", "banana"),
    ("coconut", "coconut"),
    ("cherry", "cherries"),
    ("pomegranate", "cherries"),
    ("lemon", "lemon"),
    ("lemony", "lemon"),
    ("lime", "lime"),
    // ------------------------------------------------------------ Flavours
    ("garlic", "garlic"),
    ("ginger", "ginger"),
    ("lemongrass", "herbs"),
    ("herb", "herbs"),
    ("herbed", "herbs"),
    ("basil", "herbs"),
    ("cilantro", "herbs"),
    ("parsley", "herbs"),
    ("dill", "herbs"),
    ("mint", "herbs"),
    ("thyme", "herbs"),
    ("rosemary", "herbs"),
    ("sage", "herbs"),
    ("tarragon", "herbs"),
    ("oregano", "herbs"),
    ("pesto", "herbs"),
    ("chimichurri", "herbs"),
    ("chili", "chili"),
    ("chile", "chili"),
    ("jalapeno", "chili"),
    ("serrano", "chili"),
    ("habanero", "chili"),
    ("chipotle", "chili"),
    ("sriracha", "chili"),
    ("gochujang", "chili"),
    ("harissa", "chili"),
    ("honey", "honey"),
    ("maple", "honey"),
    ("maple syrup", "honey"),
    ("syrup", "honey"),
    ("agave", "honey"),
    ("molasses", "honey"),
    ("peanut", "nuts"),
    ("peanut butter", "nuts"),
    ("almond", "nuts"),
    ("cashew", "nuts"),
    ("walnut", "nuts"),
    ("pecan", "nuts"),
    ("pistachio", "nuts"),
    ("pine nut", "nuts"),
    ("hazelnut", "nuts"),
    ("sesame", "spice"),
    ("sesame seed", "spice"),
    ("tahini", "jar"),
    ("seed", "spice"),
    ("salt", "spice"),
    ("pepper", "spice"),
    ("black pepper", "spice"),
    ("peppercorn", "spice"),
    ("pepper flake", "spice"),
    ("red pepper flake", "spice"),
    ("crushed red pepper", "spice"),
    ("ground red pepper", "spice"),
    ("paprika", "spice"),
    ("cumin", "spice"),
    ("coriander", "spice"),
    ("turmeric", "spice"),
    ("cinnamon", "spice"),
    ("nutmeg", "spice"),
    ("cayenne", "spice"),
    ("powder", "spice"),
    ("seasoning", "spice"),
    ("spice", "spice"),
    ("garam masala", "spice"),
    ("za atar", "spice"),
    ("sumac", "spice"),
    ("bay leaf", "spice"),
    ("dried oregano", "spice"),
    ("dried thyme", "spice"),
    ("dried basil", "spice"),
    ("dried dill", "spice"),
    ("italian seasoning", "spice"),
    // ticket #158: sugar is sugar, not the salt shaker. A sugar snap pea is a pea.
    ("sugar", "sugar"),
    ("brown sugar", "sugar"),
    ("white sugar", "sugar"),
    ("granulated sugar", "sugar"),
    ("cane sugar", "sugar"),
    ("caster sugar", "sugar"),
    ("coconut sugar", "sugar"),
    ("powdered sugar", "sugar"),
    ("icing sugar", "sugar"),
    ("confectioners sugar", "sugar"),
    ("sugar cube", "sugar"),
    ("sugar snap", "peas"),
    ("sugar snap pea", "peas"),
    ("baking soda", "spice"),
    ("baking powder", "spice"),
    // ticket #154: an oil or a vinegar is its own bottle, whatever it's made from ("rice vinegar" is no rice,
    // "olive oil" no olive).
    ("oil", "oil"),
    ("olive oil", "oil"),
    ("coconut oil", "oil"),
    ("avocado oil", "oil"),
    ("peanut oil", "oil"),
    ("sesame oil", "oil"),
    ("vinegar", "vinegar"),
    ("rice vinegar", "vinegar"),
    ("rice wine vinegar", "vinegar"),
    ("wine vinegar", "vinegar"),
    ("cider vinegar", "vinegar"),
    ("apple cider vinegar", "vinegar"),
    ("balsamic", "vinegar"),
    ("balsamic vinegar", "vinegar"),
    ("sauce", "sauce"),
    ("soy sauce", "sauce"),
    ("tamari", "sauce"),
    ("broth", "sauce"),
    ("stock", "sauce"),
    ("wine", "sauce"),
    ("mirin", "sauce"),
    ("glaze", "sauce"),
    ("dressing", "sauce"),
    ("teriyaki", "sauce"),
    ("water", "water"),
    ("mayonnaise", "jar"),
    ("mayo", "jar"),
    ("aioli", "jar"),
    ("mustard", "jar"),
    ("miso", "jar"),
    ("ketchup", "jar"),
    ("jam", "jar"),
    ("paste", "jar"),
    ("chutney", "jar"),
    ("relish", "jar"),
];

/// Table phrases whose icon only looks like the food (celery drawn as a cucumber, couscous as rice, a skillet as
/// a stir-fry box). They give an ingredient row its icon, but never put an icon on a dish picture, where a person
/// would read it as the dish's content.
pub const LOOKALIKE: &[&str] = &[
    "quesadilla",
    "enchilada",
    "skillet",
    "paella",
    "poke",
    "meatball",
    "brussels sprout",
    "leek",
    "chive",
    "celery",
    "squash",
    "spaghetti squash",
    "kabocha",
    "delicata",
    "yam",
    "asparagus",
    "okra",
    "couscous",
    "quinoa",
    "farro",
    "barley",
    "bulgur",
    "polenta",
    "grits",
    "kimchi",
    "lemongrass",
    "scallop",
    "lobster",
    "mussel",
    "clam",
    "maple",
    "maple syrup",
    "syrup",
    "agave",
    "molasses",
    "raspberry",
    "cranberry",
    "pomegranate",
    "apricot",
    "clementine",
];

/// Icons that never go on a dish picture: they show no food a person would recognise there (a jar, a shaker, a
/// pouring liquid, a bottle of oil or vinegar, a sheaf, a bag of flour, a bowl of sugar, a glass of milk or pot of
/// yogurt next to the plate, the plate itself).
const NOT_ON_A_DISH: &[&str] = &[
    GENERIC, "water", "spice", "sugar", "sauce", "oil", "vinegar", "grain", "flour", "milk",
    "yogurt", PLATE, "bowl",
];

/// Icons that are only a container ("a bowl", "a plate", "a jar"): never the centre of a dish picture, since an
/// empty container shows none of the dish's food. "Rice Bowl" centres its protein instead.
pub const CONTAINERS: &[&str] = &[PLATE, GENERIC, "bowl"];

/// A dish's base when its title names one ("Spinach Orzo", "Mushroom Risotto"): it takes the centre ahead of a
/// main "protein" that is only a cheese.
const BASES: &[&str] = &["pasta", "noodles", "rice"];

/// Sides that are the dish's starch, which a Recipe's ingredient fallback takes after its vegetable.
const STARCHES: &[&str] = &[
    "rice",
    "pasta",
    "noodles",
    "bread",
    "flatbread",
    "potato",
    "sweet_potato",
    "corn",
];

/// [`TABLE`] read once: each phrase's words → its icon name, and whether it is a [`LOOKALIKE`].
fn phrases() -> &'static [(Vec<String>, &'static str, bool)] {
    use std::sync::LazyLock;
    static PHRASES: LazyLock<Vec<(Vec<String>, &'static str, bool)>> = LazyLock::new(|| {
        let lookalike: Vec<Vec<String>> = LOOKALIKE.iter().map(|p| words(p)).collect();
        let mut all: Vec<(Vec<String>, &'static str, bool)> = TABLE
            .iter()
            .map(|(phrase, name)| {
                let w = words(phrase);
                let like = lookalike.contains(&w);
                (w, *name, like)
            })
            .collect();
        // Longest first, so the first phrase matching at a word is the longest one there.
        all.sort_by_key(|(w, _, _)| std::cmp::Reverse(w.len()));
        all
    });
    &PHRASES
}

/// The words of a name or title, as the table reads them. "Peppers" alone are bell peppers (on a card, "with
/// Charred Peppers"), while "pepper" is the spice.
fn tokens(text: &str) -> Vec<String> {
    let text = text.to_lowercase();
    let marked: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    // "Peppers" alone, or after a colour, are bell peppers; "jalapeño peppers" and the like are chilies; "bell
    // peppers" stay "bell pepper", so "red bell peppers" read as "red bell pepper" (ticket #158).
    const HOT: &[&str] = &[
        "chili",
        "chile",
        "chilli",
        "jalapeno",
        "jalapeño",
        "chipotle",
        "serrano",
        "habanero",
        "cayenne",
        "thai",
        "hot",
    ];
    let marked: Vec<&str> = marked
        .iter()
        .enumerate()
        .map(|(k, w)| match *w {
            "peppers" if k > 0 && HOT.contains(&marked[k - 1]) => "chili",
            "peppers" if k > 0 && marked[k - 1] == "bell" => "pepper",
            "peppers" => "bellpepper",
            w => w,
        })
        .collect();
    words(&marked.join(" "))
}

/// Every table phrase in `text`, left to right, the longest at each word: (icon name, is a lookalike).
fn found(text: &str) -> Vec<(&'static str, bool)> {
    let toks = tokens(text);
    let mut out = Vec::new();
    let mut i = 0;
    while i < toks.len() {
        let hit = phrases()
            .iter()
            .find(|(w, _, _)| toks[i..].starts_with(w.as_slice()));
        match hit {
            Some((w, name, like)) => {
                out.push((*name, *like));
                i += w.len();
            }
            None => i += 1,
        }
    }
    out
}

/// Every icon `text` names, in reading order (lookalikes included): what an ingredient row can show.
pub fn named(text: &str) -> Vec<&'static str> {
    found(text).into_iter().map(|(n, _)| n).collect()
}

/// The icons `text` names that may go on a dish picture: no [`LOOKALIKE`], nothing in [`NOT_ON_A_DISH`].
pub fn named_on_a_dish(text: &str) -> Vec<&'static str> {
    found(text)
        .into_iter()
        .filter(|(n, like)| !like && !NOT_ON_A_DISH.contains(n))
        .map(|(n, _)| n)
        .collect()
}

/// The bundled icon with this name.
pub fn by_name(name: &str) -> Option<&'static Icon> {
    ICONS.iter().find(|i| i.name == name)
}

/// The icon an ingredient name shows, or `None` when the table knows none of its words.
pub fn known_icon(name: &str) -> Option<&'static str> {
    named(name).last().copied()
}

/// The icon an ingredient name shows: [`known_icon`], else [`GENERIC`] (a jar).
pub fn icon(name: &str) -> &'static str {
    known_icon(name).unwrap_or(GENERIC)
}

fn role(name: &str) -> Option<Role> {
    by_name(name).map(|i| i.role)
}

/// About how heavy an ingredient line is, in grams: the nutrition table's weight when it knows the food, else a
/// rough one from the unit. Only used to find a Recipe's main ingredients.
fn grams(i: &Ingredient) -> f64 {
    let Some(amount) = i.amount else { return 0.0 };
    if let Some(g) = crate::nutrition::food_for(&i.name)
        .and_then(|food| crate::nutrition::grams(food, amount, i.unit))
    {
        return g;
    }
    amount
        * match i.unit {
            Unit::G | Unit::Ml => 1.0,
            Unit::Oz => 28.35,
            Unit::FlOz => 29.6,
            Unit::Lb => 453.6,
            Unit::Cup => 240.0,
            Unit::Tbsp => 15.0,
            Unit::Tsp => 5.0,
            Unit::Count => 100.0,
            Unit::Clove => 5.0,
            Unit::Can => 400.0,
            Unit::Pinch | Unit::ToTaste => 0.0,
        }
}

/// A Recipe's main ingredients as dish icons: its heaviest non-Pantry protein, then vegetable, then starch, then
/// the rest by weight. What a Recipe's picture falls back to when its words name no food.
fn main_ingredients(ingredients: &[Ingredient]) -> Vec<&'static str> {
    let mut lines: Vec<(f64, usize, &'static str)> = ingredients
        .iter()
        .enumerate()
        .filter(|(_, i)| !i.pantry)
        .filter_map(|(k, i)| {
            // The line's own icon ("Chicken broth" is a broth, not chicken), when it may go on a dish.
            let (name, like) = found(&i.name).last().copied()?;
            (!like && !NOT_ON_A_DISH.contains(&name)).then(|| (grams(i), k, name))
        })
        .collect();
    lines.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let heaviest = |want: &dyn Fn(&str) -> bool| lines.iter().map(|l| l.2).find(|n| want(n));
    let mut out: Vec<&'static str> = Vec::new();
    for pick in [
        heaviest(&|n| role(n) == Some(Protein)),
        heaviest(&|n| role(n) == Some(Side) && !STARCHES.contains(&n)),
        heaviest(&|n| STARCHES.contains(&n)),
    ]
    .into_iter()
    .flatten()
    .chain(lines.iter().map(|l| l.2))
    {
        if !out.contains(&pick) {
            out.push(pick);
        }
    }
    out
}

/// A Menu card's picture from its title, subtitle and main protein (see the module docs).
pub fn dish(title: &str, subtitle: &str, main_protein: &str) -> DishPicture {
    dish_with(title, subtitle, main_protein, &[])
}

/// A full Recipe's picture: as [`dish`], falling back to its own main ingredients when its words name no food.
pub fn recipe_picture(draft: &RecipeDraft) -> DishPicture {
    dish_with(
        &draft.title,
        &draft.subtitle,
        &draft.main_protein,
        &draft.ingredients,
    )
}

/// The icon of ground meat (ticket #158).
const GROUND: &str = "ground_meat";

/// Whole-cut icons whose animal also comes ground: a poultry leg, a steak, a joint.
const GROUNDABLE: &[&str] = &["chicken", "beef", "meat"];

/// A main protein's icon `found` as [`GROUND`] when one of `texts` (the title, subtitle or an ingredient name)
/// names that animal ground ("turkey" and "Ground turkey", "beef" and "Beef, Ground"), else `found` itself.
fn ground_or<'a>(
    found: &'static str,
    main_protein: &str,
    texts: impl IntoIterator<Item = &'a str>,
) -> &'static str {
    if !GROUNDABLE.contains(&found) {
        return found;
    }
    let animal = words(main_protein);
    let ground = texts.into_iter().any(|t| {
        named(t).contains(&GROUND) && {
            let w = words(t);
            animal.iter().all(|a| w.contains(a))
        }
    });
    if ground { GROUND } else { found }
}

/// The picture from a dish's words, then its ingredients: the dish named in the title first, then the main
/// protein, the other foods named, and flavours last, at most [`MAX_ICONS`]; every icon is a food the title,
/// subtitle, main protein or ingredient list names.
fn dish_with(
    title: &str,
    subtitle: &str,
    main_protein: &str,
    ingredients: &[Ingredient],
) -> DishPicture {
    // (role order, reading order, name): the dish named in the title, the main protein, then the rest.
    let mut ranked: Vec<(u8, usize, &'static str)> = Vec::new();
    // The whole cut a main protein used ground stands in for (ticket #158): never drawn next to its mince.
    let mut minced: Option<&'static str> = None;
    fn add(ranked: &mut Vec<(u8, usize, &'static str)>, rank: u8, name: &'static str) {
        if !ranked.iter().any(|(_, _, n)| *n == name) {
            let at = ranked.len();
            ranked.push((rank, at, name));
        }
    }
    let role_rank = |name: &str, in_title: bool| match role(name) {
        Some(Dish) if in_title => 0,
        Some(Protein) => 2,
        Some(Dish) | Some(Side) | None => 3,
        Some(Flavour) | Some(Tool) => 4,
    };
    for name in named_on_a_dish(title) {
        add(&mut ranked, role_rank(name, true), name);
    }
    // The main protein, ahead of any other food, behind the dish ("feta" or "halloumi" count too). A cheese
    // "protein" yields to the base the title names: "Lemony Spinach Orzo" centres the orzo, not the feta.
    if let Some(cut) = named_on_a_dish(main_protein).last().copied()
        && matches!(role(cut), Some(Protein) | Some(Side))
    {
        // Ticket #158: a turkey the Recipe uses ground ("Ground turkey") is the mince, not a poultry leg.
        let texts = [title, subtitle]
            .into_iter()
            .chain(ingredients.iter().map(|i| i.name.as_str()));
        let protein = ground_or(cut, main_protein, texts);
        minced = (protein != cut).then_some(cut);
        let base = (role(protein) != Some(Protein))
            .then(|| {
                ranked
                    .iter()
                    .map(|(_, _, n)| *n)
                    .find(|n| BASES.contains(n))
            })
            .flatten();
        ranked.retain(|(_, _, n)| *n != protein && *n != cut && Some(*n) != base);
        if let Some(base) = base {
            add(&mut ranked, 1, base);
        }
        add(&mut ranked, 1, protein);
    }
    for name in named_on_a_dish(subtitle) {
        if Some(name) == minced {
            continue;
        }
        add(&mut ranked, role_rank(name, false), name);
    }
    // Words that name only flavours, or nothing: the Recipe's own main ingredients.
    if !ranked.iter().any(|(rank, _, _)| *rank < 4) {
        for name in main_ingredients(ingredients) {
            add(&mut ranked, 2, name);
        }
    }
    ranked.sort_by_key(|(rank, at, _)| (*rank, *at));
    let mut icons: Vec<String> = ranked
        .iter()
        .take(MAX_ICONS)
        .map(|(_, _, n)| n.to_string())
        .collect();
    if icons.is_empty() {
        icons.push(PLATE.to_string());
    }

    // Colours from the ingredients: the dish icon's own colour only when it is alone.
    let colours: Vec<&str> = {
        let ingredients: Vec<&str> = icons
            .iter()
            .filter_map(|n| by_name(n))
            .filter(|i| i.role != Dish)
            .map(|i| i.colour)
            .collect();
        if ingredients.is_empty() {
            icons
                .iter()
                .filter_map(|n| by_name(n))
                .map(|i| i.colour)
                .collect()
        } else {
            ingredients
        }
    };
    let first = colours.first().copied().unwrap_or("#b9c4cc");
    let second = colours.get(1).copied().unwrap_or(first);
    DishPicture {
        icons,
        background: mix(first, "#ffffff", 0.78),
        accent: mix(second, "#000000", 0.08),
        turn: (fnv1a(&format!(
            "{}|{}",
            tokens(title).join(" "),
            tokens(subtitle).join(" ")
        )) % 360) as u16,
    }
}

/// A card's picture, worked out now (cards stored before ticket #104 have none). The store gives a card whose
/// Recipe is written that Recipe's picture instead ([`recipe_picture`]), so the two always match.
pub fn dress_card(card: &mut RecipeCard) {
    card.picture = dish(&card.title, &card.subtitle, &card.main_protein);
}

/// A Recipe's picture, ingredient icons and Step pictures, worked out now.
pub fn dress_recipe(recipe: &mut Recipe) {
    let d = &recipe.draft;
    recipe.picture = recipe_picture(d);
    recipe.ingredient_icons = d
        .ingredients
        .iter()
        .map(|i| (i.id.clone(), icon(&i.name).to_string()))
        .collect::<BTreeMap<_, _>>();
    // ticket #148: each step's picture.
    let pictures: Vec<Option<StepPicture>> = d
        .steps
        .iter()
        .map(|s| step_picture(s, &d.ingredients))
        .collect();
    for (step, picture) in recipe.draft.steps.iter_mut().zip(pictures) {
        step.picture = picture;
    }
}

// ----- ticket #148: Step pictures

/// A step's ingredients on its picture, at most.
pub const MAX_STEP_INGREDIENTS: usize = 3;

/// The shallow pan: Noto's shallow pan of food, which is also the stir-fry dish icon.
const SHALLOW_PAN: &str = "stir_fry";

/// What a word of a step names: a tool (an icon name), with a small mark for the action, or the dish itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Tool(&'static str, Option<&'static str>),
    /// "Serve", "Plate": the Recipe's Dish picture.
    Dish,
    /// A phrase that only looks like an action ("brown sugar", "the rest of"): read past it.
    Not,
}

use Action::{Dish as Served, Not, Tool as Uses};

const PAN: Action = Uses("frying_pan", None);
const SEAR: Action = Uses("frying_pan", Some("fire"));
const SHALLOW: Action = Uses(SHALLOW_PAN, None);
const POT: Action = Uses("pot", None);
const STEAMER: Action = Uses("pot", Some("steam"));
const OVEN: Action = Uses("oven", None);
const GRILL: Action = Uses("grill", None);
const BOARD: Action = Uses("cutting_board", Some("knife"));
const REST: Action = Uses("cutting_board", Some("timer"));
const BOWL: Action = Uses("bowl", None);
const STIR: Action = Uses("bowl", Some("spoon"));
const MARINATE: Action = Uses("bowl", Some("timer"));
const WHISK: Action = Uses("whisk", None);

/// Cooking verbs and the tools steps name → what the Step picture draws. Read with the ingredient table's word
/// normalisation, but words kept as written ([`words_as_written`]: lowercased, accents dropped, not made singular),
/// the longest phrase at each word; verbs only in their plain form ("Sear the chicken"), since a step's "seared",
/// "chopped", "diced" or "slices" mostly describe an ingredient ("diced tomatoes", "lemon slices").
pub const ACTIONS: &[(&str, Action)] = &[
    // ------------------------------------------------------------ Frying pan
    ("sear", SEAR),
    ("char", SEAR),
    ("blacken", SEAR),
    ("fry", PAN),
    ("pan fry", PAN),
    ("pan sear", SEAR),
    ("saute", PAN),
    ("brown", PAN),
    ("crisp", PAN),
    ("caramelize", PAN),
    ("caramelise", PAN),
    ("melt", PAN),
    ("sizzle", PAN),
    ("pan", PAN),
    ("pans", PAN),
    ("skillet", PAN),
    ("skillets", PAN),
    ("frying pan", PAN),
    ("saute pan", PAN),
    ("griddle", PAN),
    ("oven safe", PAN),
    ("ovenproof", PAN),
    ("ovenproof pan", PAN),
    // ------------------------------------------------------------ Shallow pan
    ("stir fry", SHALLOW),
    ("braise", SHALLOW),
    ("wok", SHALLOW),
    // ------------------------------------------------------------ Pot
    ("boil", POT),
    ("simmer", POT),
    ("blanch", POT),
    ("poach", POT),
    ("drain", POT),
    ("pot", POT),
    ("pots", POT),
    ("saucepan", POT),
    ("saucepans", POT),
    ("stockpot", POT),
    ("dutch oven", POT),
    ("steam", STEAMER),
    ("steamer", STEAMER),
    // ------------------------------------------------------------ Oven or sheet pan
    ("roast", OVEN),
    ("bake", OVEN),
    ("broil", OVEN),
    ("preheat", OVEN),
    ("oven", OVEN),
    ("broiler", OVEN),
    ("sheet pan", OVEN),
    ("sheet pans", OVEN),
    ("baking sheet", OVEN),
    ("baking sheets", OVEN),
    ("baking dish", OVEN),
    ("baking pan", OVEN),
    ("cake pan", OVEN),
    ("loaf pan", OVEN),
    ("roasting pan", OVEN),
    ("grill pan", GRILL),
    // ------------------------------------------------------------ Grill
    ("grill", GRILL),
    ("barbecue", GRILL),
    ("bbq", GRILL),
    // ------------------------------------------------------------ Knife and board
    ("chop", BOARD),
    ("dice", BOARD),
    ("slice", BOARD),
    ("mince", BOARD),
    ("cut", BOARD),
    ("halve", BOARD),
    ("julienne", BOARD),
    ("peel", BOARD),
    ("trim", BOARD),
    ("carve", BOARD),
    ("grate", BOARD),
    ("shred", BOARD),
    ("cutting board", BOARD),
    ("rest", REST),
    // ------------------------------------------------------------ Bowl
    ("mix", STIR),
    ("stir", STIR),
    ("fold", STIR),
    ("combine", BOWL),
    ("toss", BOWL),
    ("mash", BOWL),
    ("coat", BOWL),
    ("dress", BOWL),
    ("bowl", BOWL),
    ("bowls", BOWL),
    ("marinate", MARINATE),
    // ------------------------------------------------------------ Whisk
    ("whisk", WHISK),
    ("beat", WHISK),
    ("emulsify", WHISK),
    // ------------------------------------------------------------ Plate: the dish itself
    ("serve", Served),
    ("plate", Served),
    ("garnish", Served),
    ("assemble", Served),
    ("build", Served),
    // ------------------------------------------------------------ Not actions
    ("brown sugar", Not),
    ("brown rice", Not),
    ("brown butter", PAN),
    ("rest of", Not),
    ("cut of", Not),
    ("cut side", Not),
    ("crisp tender", Not),
    ("to serve", Not),
    ("for serving", Not),
    ("for garnish", Not),
    ("to garnish", Not),
];

/// Verbs that say little on their own ("Heat oil in a large pan", "Preheat the grill", "Cook the orzo in a pot"):
/// the step's picture is the tool named within the next [`LOOK_AHEAD`] words, else this default (the oven for
/// "preheat"; for "heat" and "cook", whatever the step names next).
const VAGUE: &[(&str, Option<Action>)] = &[("preheat", Some(OVEN)), ("heat", None), ("cook", None)];
const LOOK_AHEAD: usize = 10;

/// The tool nouns among [`ACTIONS`]: what a [`VAGUE`] verb looks ahead for.
const TOOL_NOUNS: &[&str] = &[
    "pan",
    "pans",
    "skillet",
    "skillets",
    "frying pan",
    "saute pan",
    "griddle",
    "ovenproof pan",
    "wok",
    "pot",
    "pots",
    "saucepan",
    "saucepans",
    "stockpot",
    "dutch oven",
    "steamer",
    "oven",
    "broiler",
    "sheet pan",
    "sheet pans",
    "baking sheet",
    "baking sheets",
    "baking dish",
    "baking pan",
    "roasting pan",
    "grill pan",
    "grill",
    "bowl",
    "bowls",
    "cutting board",
];

/// Words that name an action only in a step's title: in its text they're mostly something else ("the rest of the
/// sauce", "build up", "on a plate").
const TITLE_ONLY: &[&str] = &["rest", "plate", "build", "assemble"];

/// [`ACTIONS`] read once, longest phrase first.
fn action_phrases() -> &'static [(Vec<String>, Action)] {
    use std::sync::LazyLock;
    static PHRASES: LazyLock<Vec<(Vec<String>, Action)>> = LazyLock::new(|| {
        let mut all: Vec<(Vec<String>, Action)> = ACTIONS
            .iter()
            .map(|(p, a)| (words_as_written(p), *a))
            .collect();
        all.sort_by_key(|(w, _)| std::cmp::Reverse(w.len()));
        all
    });
    &PHRASES
}

/// The phrase of [`ACTIONS`] at `toks[i]`, the longest one; title-only words count only in a title.
fn phrase_at(toks: &[String], i: usize, in_title: bool) -> Option<&'static (Vec<String>, Action)> {
    action_phrases().iter().find(|(w, _)| {
        toks[i..].starts_with(w.as_slice())
            && (in_title || w.len() > 1 || !TITLE_ONLY.contains(&w[0].as_str()))
    })
}

/// The tool a [`VAGUE`] verb at `toks[at]` names within the next [`LOOK_AHEAD`] words.
fn tool_after(toks: &[String], at: usize) -> Option<Action> {
    (at + 1..toks.len().min(at + 1 + LOOK_AHEAD)).find_map(|j| {
        phrase_at(toks, j, false)
            .filter(|(w, _)| TOOL_NOUNS.contains(&w.join(" ").as_str()))
            .map(|(_, a)| *a)
    })
}

/// The first action `text` names, reading left to right, the longest phrase at each word.
fn first_action(text: &str, in_title: bool) -> Option<Action> {
    let toks = words_as_written(text);
    let mut i = 0;
    while i < toks.len() {
        if let Some((_, default)) = VAGUE.iter().find(|(v, _)| toks[i] == *v) {
            if let Some(tool) = tool_after(&toks, i).or(*default) {
                return Some(tool);
            }
            i += 1;
            continue;
        }
        let hit = phrase_at(&toks, i, in_title);
        match hit {
            Some((_, Not)) | None => {
                i += hit.map_or(1, |(w, _)| w.len());
            }
            Some((_, action)) => return Some(*action),
        }
    }
    None
}

/// The action a step names: its title's first, else its text's first.
pub fn step_action(step: &Step) -> Option<Action> {
    step.title
        .as_deref()
        .and_then(|t| first_action(t, true))
        .or_else(|| first_action(&step.text, false))
}

/// The icons of a step's own ingredients (its `ingredient_ids`) on its picture: proteins first, then sides, then
/// flavours, each group in the step's order; never the generic jar; at most [`MAX_STEP_INGREDIENTS`]. Pantry items
/// (salt, pepper, oil) only when the step has no other ingredient with an icon (ticket #154): "Sear the chicken"
/// shows the chicken, not chicken, oil and salt, while "Season with salt" still shows the salt.
fn step_ingredients(step: &Step, ingredients: &[Ingredient]) -> Vec<String> {
    let mut found: Vec<(u8, bool, usize, &'static str)> = step
        .ingredient_ids
        .iter()
        .filter_map(|id| ingredients.iter().find(|i| i.id == *id))
        .enumerate()
        .filter_map(|(at, i)| {
            let name = known_icon(&i.name).filter(|n| *n != GENERIC)?;
            let rank = match role(name) {
                Some(Protein) => 0,
                Some(Dish) | Some(Side) | None => 1,
                Some(Flavour) | Some(Tool) => 2,
            };
            Some((rank, i.pantry, at, name))
        })
        .collect();
    if found.iter().any(|(_, pantry, _, _)| !pantry) {
        found.retain(|(_, pantry, _, _)| !pantry);
    }
    found.sort_by_key(|(rank, _, at, _)| (*rank, *at));
    let mut out: Vec<String> = Vec::new();
    for (_, _, _, name) in found {
        if out.len() < MAX_STEP_INGREDIENTS && !out.iter().any(|n| n == name) {
            out.push(name.to_string());
        }
    }
    out
}

/// A step's picture, from its title, text and `ingredient_ids` (see the module docs). The same step always gives the
/// same picture.
pub fn step_picture(step: &Step, ingredients: &[Ingredient]) -> Option<StepPicture> {
    let shown = step_ingredients(step, ingredients);
    match step_action(step) {
        Some(Served) => Some(StepPicture::Dish),
        Some(Uses(tool, mark)) => Some(StepPicture::Tool {
            tool: tool.to_string(),
            mark: mark.map(str::to_string),
            ingredients: shown,
        }),
        Some(Not) | None if shown.is_empty() => None,
        Some(Not) | None => Some(StepPicture::Ingredients { ingredients: shown }),
    }
}
// ----- end ticket #148

/// `a` moved `t` of the way to `b` (0 = a, 1 = b), both "#rrggbb".
fn mix(a: &str, b: &str, t: f64) -> String {
    let rgb = |s: &str| {
        let n = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0);
        [(n >> 16) & 0xff, (n >> 8) & 0xff, n & 0xff].map(f64::from)
    };
    let (a, b) = (rgb(a), rgb(b));
    let c: Vec<String> = (0..3)
        .map(|k| format!("{:02x}", (a[k] + (b[k] - a[k]) * t).round() as u8))
        .collect();
    format!("#{}", c.concat())
}

/// FNV-1a, 32 bits: a small hash that never changes between builds or machines (std's hasher may).
fn fnv1a(s: &str) -> u32 {
    s.bytes().fold(0x811c_9dc5, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_thing_named_is_the_ingredient() {
        for (name, want) in [
            ("Boneless skinless chicken breasts", "chicken"),
            ("Chicken broth", "sauce"),
            ("Peanut butter", "nuts"),
            ("Sweet potato", "sweet_potato"),
            ("Russet potatoes", "potato"),
            ("Corn tortillas", "flatbread"),
            ("Frozen corn", "corn"),
            ("Green bell pepper", "bell_pepper"),
            ("Red peppers", "red_bell_pepper"),
            ("Red bell pepper", "red_bell_pepper"),
            ("Red bell peppers", "red_bell_pepper"),
            ("Roasted red peppers", "red_bell_pepper"),
            ("Yellow bell pepper", "yellow_bell_pepper"),
            ("Orange bell peppers", "orange_bell_pepper"),
            ("Mini sweet peppers", "bell_pepper"),
            ("Crushed red pepper", "spice"),
            ("Zucchini", "zucchini"),
            ("Courgettes", "zucchini"),
            ("Zucchini squash", "zucchini"),
            ("Yellow squash", "yellow_squash"),
            ("Summer squash", "yellow_squash"),
            ("Yellow summer squash", "yellow_squash"),
            ("Crookneck squash", "yellow_squash"),
            ("Butternut squash", "butternut_squash"),
            ("Butternut squash, cubed", "butternut_squash"),
            ("Acorn squash", "butternut_squash"),
            ("Spaghetti squash", "butternut_squash"),
            ("Squash", "butternut_squash"),
            ("Pumpkin puree", "pumpkin"),
            ("Pumpkin seeds", "spice"),
            ("Pepitas", "spice"),
            ("Squash, Yellow", "yellow_squash"),
            ("Squash, Summer", "yellow_squash"),
            ("Kabocha squash", "butternut_squash"),
            ("Bell Peppers, Red", "red_bell_pepper"),
            ("Bell Pepper, Yellow", "yellow_bell_pepper"),
            ("Ground turkey", "ground_meat"),
            (
                "Good & Gather All Natural 99/1 Ground Turkey",
                "ground_meat",
            ),
            ("Market Pantry Beef, Ground, 93/7", "ground_meat"),
            ("Lean ground beef", "ground_meat"),
            ("Ground pork", "ground_meat"),
            ("Ground chicken", "ground_meat"),
            ("Beef mince", "ground_meat"),
            ("Turkey breast", "chicken"),
            ("Ground cumin", "spice"),
            ("Spice World Garlic, Minced", "garlic"),
            ("Sugar", "sugar"),
            ("Brown sugar", "sugar"),
            ("Powdered sugar", "sugar"),
            ("Confectioners' sugar", "sugar"),
            ("Sugar snap peas", "peas"),
            ("Salt", "spice"),
            ("Jalapeño peppers", "chili"),
            ("Chipotle peppers in adobo", "chili"),
            ("Black pepper", "spice"),
            ("Red pepper flakes", "spice"),
            ("Cherry tomatoes", "tomato"),
            ("Green beans", "green_beans"),
            ("Snap peas", "peas"),
            ("Olive oil", "oil"),
            ("Toasted sesame oil", "oil"),
            ("Rice vinegar", "vinegar"),
            ("Apple cider vinegar", "vinegar"),
            ("Green apple", "green_apple"),
            ("Cauliflower", "cauliflower"),
            ("Greek yogurt", "yogurt"),
            ("Sour cream", "yogurt"),
            ("Whole milk", "milk"),
            ("Cornstarch", "flour"),
            ("Scallions", "scallions"),
            ("Green onions", "scallions"),
            ("Red onion", "onion"),
            ("Leeks", "scallions"),
            ("Cauliflower rice", "cauliflower"),
            ("Avocado oil", "oil"),
            ("Rice flour", "flour"),
            ("Black beans", "beans"),
            ("Pita bread", "flatbread"),
            ("Jalapeño", "chili"),
            ("Extra-firm tofu", "tofu"),
            ("Tempeh", "tempeh"),
            ("Long-grain white rice", "rice"),
            ("Whole grain mustard", "jar"),
            ("Dried oregano", "spice"),
            ("Fresh oregano", "herbs"),
        ] {
            assert_eq!(icon(name), want, "{name}");
        }
        assert_eq!(known_icon("Unobtainium"), None);
        assert_eq!(icon("Unobtainium"), GENERIC);
    }

    #[test]
    fn a_card_draws_its_dish_then_protein_then_sides() {
        let p = dish(
            "Crispy Cod Tacos",
            "with Cabbage Slaw & Chipotle Mayo",
            "cod",
        );
        assert_eq!(p.icons, ["taco", "fish", "leafy_greens", "chili"]);
        // A bowl is a container: the protein takes the centre.
        let p = dish(
            "Chicken Fajita Rice Bowl",
            "with Charred Peppers",
            "chicken",
        );
        assert_eq!(p.icons, ["chicken", "rice", "bell_pepper"]);
        // A cheese main yields to the base the title names; a cheese title keeps the cheese.
        let p = dish("Lemony Spinach Orzo", "with Feta & Peas", "feta");
        assert_eq!(p.icons[..2], ["pasta", "cheese"]);
        let p = dish(
            "Honey Garlic Chicken",
            "with Roasted Broccoli & Jasmine Rice",
            "chicken",
        );
        assert_eq!(p.icons, ["chicken", "broccoli", "rice", "honey"]);
        // "Peppers" on a card are bell peppers.
        let p = dish(
            "Sheet Pan Halloumi",
            "with Peppers & Herbed Couscous",
            "halloumi",
        );
        // Couscous only looks like rice, so it stays off the picture.
        assert_eq!(p.icons, ["cheese", "bell_pepper", "herbs"]);
        assert!(p.background.starts_with('#') && p.background.len() == 7);
        assert!(p.turn < 360);
    }

    #[test]
    fn a_tofu_or_tempeh_dish_centres_it_not_beans() {
        let p = dish("Crispy Tofu", "with Jasmine Rice & Broccoli", "tofu");
        assert_eq!(p.icons, ["tofu", "rice", "broccoli"]);
        let p = dish(
            "Ginger Tofu Stir Fry",
            "with Snap Peas & Jasmine Rice",
            "tofu",
        );
        assert_eq!(p.icons, ["stir_fry", "tofu", "peas", "rice"]);
        let p = dish(
            "Smoky Tempeh Tacos",
            "with Black Beans & Lime Crema",
            "tempeh",
        );
        assert_eq!(p.icons, ["taco", "tempeh", "beans", "lime"]);
        let p = dish("Tofu & Tempeh Bowl", "", "tempeh");
        assert_eq!(p.icons, ["tempeh", "tofu"]);
    }

    #[test]
    fn a_recipe_whose_words_name_no_food_draws_its_main_ingredients() {
        let line = |name: &str, amount: f64, unit: Unit, pantry: bool| Ingredient {
            id: name.into(),
            name: name.into(),
            amount: Some(amount),
            unit,
            pantry,
            note: None,
            contains: vec![],
        };
        let ingredients = [
            line("Olive oil", 2.0, Unit::Tbsp, true),
            line("Jasmine rice", 0.75, Unit::Cup, false),
            line("Garlic", 3.0, Unit::Clove, false),
            line("Broccoli florets", 8.0, Unit::Oz, false),
            line("Pork tenderloin", 12.0, Unit::Oz, false),
        ];
        let p = dish_with("Grandma's Special", "with Her Sauce", "", &ingredients);
        assert_eq!(p.icons, ["meat", "broccoli", "rice", "garlic"]);
        // A broth is a broth, however heavy: it never makes the dish's protein.
        let mut with_broth = ingredients.to_vec();
        with_broth.push(line("Chicken broth", 2.0, Unit::Cup, false));
        let p = dish_with("Grandma's Special", "", "", &with_broth);
        assert_eq!(p.icons, ["meat", "broccoli", "rice", "garlic"]);
        // A title naming only flavours still gets the mains, flavour last.
        let p = dish_with("Garlic Delight", "", "", &ingredients);
        assert_eq!(p.icons, ["meat", "broccoli", "rice", "garlic"]);
    }

    /// Ticket #154: an oil, a vinegar or a flour named after a food never puts that food on a dish, and the
    /// lookalikes (a leek, chives drawn as scallions) stay off it too.
    #[test]
    fn bottles_and_lookalikes_stay_off_a_dish() {
        for (text, want) in [
            ("with Avocado Oil Drizzle", vec![]),
            ("with Olive Oil & Rice Vinegar", vec![]),
            ("with Apple Cider Vinegar Slaw", vec!["leafy_greens"]),
            ("Leek Gratin", vec![]),
            ("Sour Cream & Chive Potatoes", vec!["potato"]),
            ("with Cauliflower Rice", vec!["cauliflower"]),
            (
                "with Green Beans & Scallions",
                vec!["green_beans", "scallions"],
            ),
        ] {
            assert_eq!(named_on_a_dish(text), want, "{text}");
        }
    }

    /// Ticket #158: a zucchini, a coloured pepper and ground meat draw as themselves on a dish, and sugar, like the
    /// salt shaker, stays off it.
    #[test]
    fn zucchini_peppers_and_ground_meat_go_on_a_dish_and_sugar_stays_off() {
        for (text, want) in [
            ("Zucchini Fritters", vec!["zucchini"]),
            ("with Roasted Courgette", vec!["zucchini"]),
            ("with Red Peppers", vec!["red_bell_pepper"]),
            (
                "Yellow Pepper & Zucchini Saute",
                vec!["yellow_bell_pepper", "zucchini"],
            ),
            ("with Charred Peppers", vec!["bell_pepper"]),
            ("Ground Turkey Tacos", vec!["ground_meat", "taco"]),
            ("Turkey Burgers", vec!["chicken", "burger"]),
            ("Brown Sugar Glazed Carrots", vec!["carrot"]),
            ("with Red Pepper Flakes", vec![]),
            ("with Sugar Snap Peas", vec!["peas"]),
        ] {
            assert_eq!(named_on_a_dish(text), want, "{text}");
        }
        // A main protein the title names ground is the mince; a turkey burger with no word of mince keeps the leg.
        assert_eq!(
            dish("Ground Turkey Tacos", "", "turkey").icons,
            ["taco", "ground_meat"]
        );
        assert_eq!(
            dish("Turkey Burgers", "", "turkey").icons,
            ["burger", "chicken"]
        );
        // A subtitle naming the same turkey doesn't bring the poultry leg back next to the mince.
        assert_eq!(
            dish("Ground Turkey Tacos", "with Seasoned Turkey", "turkey").icons,
            ["taco", "ground_meat"]
        );
    }

    /// Ticket #164: yellow and summer squash, butternut and pumpkin draw as themselves on a dish; a bare squash
    /// (acorn, spaghetti) is drawn as a butternut, so it stays off, and so does a sweet potato's lookalike yam.
    #[test]
    fn yellow_squash_butternut_and_pumpkin_go_on_a_dish() {
        for (text, want) in [
            ("Yellow Squash Gratin", vec!["yellow_squash"]),
            ("with Roasted Summer Squash", vec!["yellow_squash"]),
            (
                "Zucchini & Yellow Summer Squash Saute",
                vec!["zucchini", "yellow_squash"],
            ),
            ("Butternut Squash Risotto", vec!["butternut_squash", "rice"]),
            ("Pumpkin Soup", vec!["pumpkin", "soup"]),
            ("Stuffed Acorn Squash", vec![]),
            ("Spaghetti Squash Boats", vec![]),
            ("Candied Yams", vec![]),
            (
                "Kale Salad with Toasted Pumpkin Seeds",
                vec!["leafy_greens", "salad"],
            ),
            ("Pumpkin Spice Pancakes", vec![]),
            ("Roasted Kabocha", vec![]),
        ] {
            assert_eq!(named_on_a_dish(text), want, "{text}");
        }
        assert_eq!(
            dish("Yellow Squash Gratin", "", "veggie").icons,
            ["yellow_squash"]
        );
    }

    #[test]
    fn nothing_known_is_a_plate() {
        let p = dish("Grandma's Special", "", "veggie");
        assert_eq!(p.icons, [PLATE]);
        assert_eq!(p, dish("Grandma's Special", "", "veggie"));
    }

    #[test]
    fn colours_mix_toward_white() {
        assert_eq!(mix("#000000", "#ffffff", 0.5), "#808080");
        assert_eq!(mix("#ff0000", "#ffffff", 0.0), "#ff0000");
    }

    #[test]
    fn every_table_phrase_names_a_bundled_icon() {
        for (phrase, name) in TABLE {
            assert!(by_name(name).is_some(), "{phrase} → {name}");
        }
        for phrase in LOOKALIKE {
            assert!(
                TABLE.iter().any(|(p, _)| p == phrase),
                "{phrase} is a table phrase"
            );
        }
        let mut names: Vec<&str> = ICONS.iter().map(|i| i.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), ICONS.len(), "icon names are unique");
    }
}
