//! Ingredient phrase → USDA FoodData Central food (`fdc_id`), written for this repo the way #95's allergen table
//! is ([`crate::allergens::TABLE`]): a longer phrase wins over the words inside it, and words in [`NEUTRAL`] need
//! no entry. Every food named here is a row of the bundled table (`data/usda-nutrition.tsv`); the table is built
//! from exactly these ids (`hellofork-dev usda-table`, see `data/USDA.md`).
//!
//! The foods are the raw or dry form a recipe measures (rice and pasta dry, meat raw, canned beans drained where USDA has a drained row). A few
//! close stand-ins are named on purpose and marked: Dijon and whole grain mustard use prepared yellow mustard,
//! any vegetable oil uses soybean oil (what US "vegetable oil" is), "Yukon Gold" potatoes use white potatoes.

/// SR Legacy (2018-04) unless marked "Foundation" (2026-04-30).
pub const NAMES: &[(&str, u32)] = &[
    // ------------------------------------------------------------ Poultry
    ("chicken", 171052),        // Chicken, broilers or fryers, meat only, raw
    ("chicken breast", 171077), // Chicken, broiler or fryers, breast, skinless, boneless, meat only, raw
    ("chicken tender", 171077),
    ("chicken cutlet", 171077),
    ("chicken thigh", 173627), // Chicken, broilers or fryers, dark meat, thigh, meat only, raw
    ("chicken wing", 172390),  // Chicken, broilers or fryers, wing, meat and skin, raw
    ("ground chicken", 171116), // Chicken, ground, raw
    ("ground turkey", 171505), // Turkey, Ground, raw
    // ------------------------------------------------------------ Meat
    ("ground beef", 171796), // Beef, ground, 85% lean meat / 15% fat, raw
    ("80 20 ground beef", 174036), // Beef, ground, 80% lean meat / 20% fat, raw
    ("90 10 ground beef", 174030), // Beef, ground, 90% lean meat / 10% fat, raw
    ("93 7 ground beef", 173110), // Beef, ground, 93% lean meat / 7% fat, raw
    ("sirloin", 171804), // Beef, top sirloin, steak, separable lean only, trimmed to 1/8" fat, select, raw
    ("sirloin steak", 171804),
    ("flank steak", 168609), // Beef, flank, steak, separable lean only, trimmed to 0" fat, choice, raw
    ("ground lamb", 174370), // Lamb, ground, raw
    ("ground pork", 167902), // Pork, fresh, ground, raw
    ("pork tenderloin", 168249), // Pork, fresh, loin, tenderloin, separable lean only, raw
    ("pork chop", 168263), // Pork, fresh, loin, center loin (chops), boneless, separable lean only, raw
    ("bacon", 168277),     // Pork, cured, bacon, unprepared
    ("italian sausage", 171631), // Sausage, Italian, pork, mild, raw
    ("chorizo", 173859),   // Sausage, pork, chorizo, link or ground, raw
    // ------------------------------------------------------------ Fish and seafood
    ("salmon", 175167),     // Fish, salmon, Atlantic, farmed, raw
    ("cod", 171955),        // Fish, cod, Atlantic, raw
    ("tilapia", 175176),    // Fish, tilapia, raw
    ("tuna steak", 175159), // Fish, tuna, fresh, yellowfin, raw
    ("halibut", 174200),    // Fish, halibut, Atlantic and Pacific, raw
    ("shrimp", 175179),     // Crustaceans, shrimp, raw
    ("scallop", 174220),    // Mollusks, scallop, mixed species, raw
    // ------------------------------------------------------------ Eggs, dairy, tofu
    ("egg", 171287),    // Egg, whole, raw, fresh
    ("butter", 173430), // Butter, without salt
    ("unsalted butter", 173430),
    ("salted butter", 173410), // Butter, salted
    ("milk", 171265),          // Milk, whole, 3.25% milkfat, with added vitamin D
    ("2 milk", 171267),        // Milk, reduced fat, fluid, 2% milkfat
    ("heavy cream", 170859),   // Cream, fluid, heavy whipping
    ("heavy whipping cream", 170859),
    ("sour cream", 171257),   // Cream, sour, cultured
    ("cream cheese", 173418), // Cheese, cream
    ("greek yogurt", 171304), // Yogurt, Greek, plain, whole milk
    ("yogurt", 171284),       // Yogurt, plain, whole milk
    ("plain yogurt", 171284),
    ("cheddar", 173414), // Cheese, cheddar
    ("cheddar cheese", 173414),
    ("parmesan", 171247), // Cheese, parmesan, grated
    ("parmesan cheese", 171247),
    ("mozzarella", 170845), // Cheese, mozzarella, whole milk
    ("mozzarella cheese", 170845),
    ("feta", 173420), // Cheese, feta
    ("feta cheese", 173420),
    ("monterey jack", 170844), // Cheese, monterey
    ("monterey jack cheese", 170844),
    ("ricotta", 170851),         // Cheese, ricotta, whole milk
    ("goat cheese", 173435),     // Cheese, goat, soft type
    ("halloumi", 173420), // stand-in: Cheese, feta (SR has no halloumi; a brined white cheese)
    ("tofu", 172475),     // Tofu, raw, firm, prepared with calcium sulfate
    ("extra firm tofu", 174290), // Tofu, extra firm, prepared with nigari
    ("tempeh", 174272),   // Tempeh
    ("edamame", 168410),  // Edamame, frozen, unprepared
    // ------------------------------------------------------------ Grains, pasta, bread
    ("rice", 168877), // Rice, white, long-grain, regular, raw, enriched
    ("jasmine rice", 168877),
    ("basmati rice", 168877),
    ("long grain rice", 168877),
    ("long grain white rice", 168877),
    ("white rice", 168877),
    ("brown rice", 169703),   // Rice, brown, long-grain, raw
    ("quinoa", 168874),       // Quinoa, uncooked
    ("couscous", 169699),     // Couscous, dry
    ("bulgur", 170688),       // Bulgur, dry
    ("pearl barley", 170284), // Barley, pearled, raw
    ("rolled oat", 173904),   // Cereals, oats, regular and quick, not fortified, dry
    ("pasta", 169736),        // Pasta, dry, enriched
    ("spaghetti", 169736),
    ("linguine", 169736),
    ("fettuccine", 169736),
    ("penne", 169736),
    ("rigatoni", 169736),
    ("fusilli", 169736),
    ("orzo", 169736),
    ("egg noodle", 169731),        // Noodles, egg, dry, enriched
    ("rice noodle", 169742),       // Rice noodles, dry
    ("soba noodle", 168906),       // Noodles, japanese, soba, dry
    ("all purpose flour", 168894), // Wheat flour, white, all-purpose, enriched, bleached
    ("flour", 168894),
    ("cornstarch", 169698), // Cornstarch
    ("panko", 174928),      // Bread, crumbs, dry, grated, plain
    ("panko breadcrumb", 174928),
    ("breadcrumb", 174928),
    ("bread", 174924), // Bread, white, commercially prepared (includes soft bread crumbs)
    ("sourdough bread", 172675), // Bread, french or vienna (includes sourdough)
    ("baguette", 172675),
    ("pita", 174915), // Bread, pita, white, enriched
    ("pita bread", 174915),
    ("naan", 171845), // Bread, naan, plain, commercially prepared, refrigerated
    ("burger bun", 172796), // Rolls, hamburger or hotdog, plain
    ("hamburger bun", 172796),
    ("corn tortilla", 175036),  // Tortillas, ready-to-bake or -fry, corn
    ("flour tortilla", 175037), // Tortillas, ready-to-bake or -fry, flour, refrigerated
    ("english muffin", 175063), // English muffins, plain, enriched
    // ------------------------------------------------------------ Beans and lentils
    ("chickpea", 173800), // Chickpeas (garbanzo beans, bengal gram), mature seeds, canned, drained solids
    ("garbanzo bean", 173800),
    ("black bean", 175188),      // Beans, black turtle, mature seeds, canned
    ("pinto bean", 174286),      // Beans, pinto, canned, drained solids
    ("kidney bean", 174285),     // Beans, kidney, red, mature seeds, canned, drained solids
    ("cannellini bean", 175204), // Beans, white, mature seeds, canned
    ("white bean", 175204),
    ("red lentil", 174284), // Lentils, pink or red, raw
    ("lentil", 172420),     // Lentils, raw
    // ------------------------------------------------------------ Vegetables
    ("onion", 170000), // Onions, raw
    ("yellow onion", 170000),
    ("white onion", 170000),
    ("red onion", 170000),
    ("scallion", 170005), // Onions, spring or scallions (includes tops and bulb), raw
    ("green onion", 170005),
    ("shallot", 170499),     // Shallots, raw
    ("garlic", 169230),      // Garlic, raw
    ("ginger", 169231),      // Ginger root, raw
    ("bell pepper", 170108), // Peppers, sweet, red, raw
    ("red bell pepper", 170108),
    ("green bell pepper", 170427),  // Peppers, sweet, green, raw
    ("yellow bell pepper", 169383), // Peppers, sweet, yellow, raw
    ("jalapeno", 168576),           // Peppers, jalapeno, raw
    ("red chili", 170106),          // Peppers, hot chili, red, raw
    ("red chili pepper", 170106),
    ("tomato", 170457), // Tomatoes, red, ripe, raw, year round average
    ("roma tomato", 170457),
    ("plum tomato", 170457),
    ("cherry tomato", 170457),
    ("grape tomato", 170457),
    ("diced tomato", 170051), // Tomatoes, red, ripe, canned, packed in tomato juice
    ("crushed tomato", 170501), // Tomatoes, crushed, canned
    ("tomato paste", 170459), // Tomato products, canned, paste, without salt added
    ("tomato sauce", 170054), // Tomato products, canned, sauce
    ("sun dried tomato", 168567), // Tomatoes, sun-dried
    ("cucumber", 168409),     // Cucumber, with peel, raw
    ("zucchini", 169291),     // Squash, summer, zucchini, includes skin, raw
    ("yellow squash", 169291),
    ("butternut squash", 169295), // Squash, winter, butternut, raw
    ("eggplant", 169228),         // Eggplant, raw
    ("carrot", 170393),           // Carrots, raw
    ("celery", 169988),           // Celery, raw
    ("broccoli", 170379),         // Broccoli, raw
    ("cauliflower", 169986),      // Cauliflower, raw
    ("brussels sprout", 170383),  // Brussels sprouts, raw
    ("asparagus", 168389),        // Asparagus, raw
    ("green bean", 169961),       // Beans, snap, green, raw
    ("snap pea", 170010),         // Peas, edible-podded, raw
    ("snow pea", 170010),
    ("pea", 170016), // Peas, green, frozen, unprepared
    ("green pea", 170016),
    ("frozen pea", 170016),
    ("corn", 169998),        // Corn, sweet, yellow, raw
    ("frozen corn", 168400), // Corn, sweet, yellow, frozen, kernels on cob, unprepared
    ("corn kernel", 169998),
    ("spinach", 168462), // Spinach, raw
    ("kale", 168421),    // Kale, raw
    ("arugula", 169387), // Arugula, raw
    ("romaine", 169247), // Lettuce, cos or romaine, raw
    ("romaine heart", 169247),
    ("romaine lettuce", 169247),
    ("iceberg lettuce", 169248), // Lettuce, iceberg (includes crisphead types), raw
    ("cabbage", 169975),         // Cabbage, raw
    ("green cabbage", 169975),
    ("red cabbage", 169977), // Cabbage, red, raw
    ("bok choy", 170390),    // Cabbage, chinese (pak-choi), raw
    ("mushroom", 169251),    // Mushrooms, white, raw
    ("white mushroom", 169251),
    ("button mushroom", 169251),
    ("cremini mushroom", 168434), // Mushrooms, brown, italian, or crimini, raw
    ("baby bella mushroom", 168434),
    ("shiitake mushroom", 169242),   // Mushrooms, shiitake, raw
    ("portobello mushroom", 169255), // Mushrooms, portabella, raw
    ("potato", 170028),              // Potatoes, white, flesh and skin, raw
    ("yukon gold potato", 170028),
    ("russet potato", 170027), // Potatoes, russet, flesh and skin, raw
    ("red potato", 170029),    // Potatoes, red, flesh and skin, raw
    ("sweet potato", 168482),  // Sweet potato, raw, unprepared
    ("avocado", 171705),       // Avocados, raw, all commercial varieties
    ("lemongrass", 168573),    // Lemon grass (citronella), raw
    ("dill pickle", 168558),   // Pickles, cucumber, dill or kosher dill
    ("pickle", 168558),
    ("kalamata olive", 169094), // Olives, ripe, canned (small-extra large)
    ("olive", 169094),
    ("caper", 172238), // Capers, canned
    // ------------------------------------------------------------ Fruit
    ("lemon", 167746),       // Lemons, raw, without peel
    ("lemon juice", 167747), // Lemon juice, raw
    ("lime", 168155),        // Limes, raw
    ("lime juice", 168156),  // Lime juice, raw
    ("orange", 169097),      // Oranges, raw, all commercial varieties
    ("apple", 171688),       // Apples, raw, with skin
    ("green apple", 168203), // Apples, raw, granny smith, with skin
    ("granny smith apple", 168203),
    ("asian pear", 168177),      // Pears, asian, raw
    ("mango", 169910),           // Mangos, raw
    ("pineapple", 169124),       // Pineapple, raw, all varieties
    ("peach", 169928),           // Peaches, yellow, raw
    ("raisin", 168165),          // Raisins, dark, seedless
    ("dried cranberry", 171723), // Cranberries, dried, sweetened
    // ------------------------------------------------------------ Herbs (fresh unless "dried")
    ("cilantro", 169997), // Coriander (cilantro) leaves, raw
    ("coriander leaf", 169997),
    ("basil", 172232),   // Basil, fresh
    ("parsley", 170416), // Parsley, fresh
    ("flat leaf parsley", 170416),
    ("mint", 173475),     // Spearmint, fresh
    ("rosemary", 173473), // Rosemary, fresh
    ("thyme", 173470),    // Thyme, fresh
    ("dill", 172233),     // Dill weed, fresh
    ("chive", 169994),    // Chives, raw
    ("bay leaf", 170917), // Spices, bay leaf
    // ------------------------------------------------------------ Spices
    ("salt", 173468), // Salt, table
    ("kosher salt", 173468),
    ("sea salt", 173468),
    ("black pepper", 170931), // Spices, pepper, black
    ("pepper", 170931),
    ("chili powder", 171319), // Spices, chili powder
    ("paprika", 171329),      // Spices, paprika
    ("smoked paprika", 171329),
    ("cumin", 170923),        // Spices, cumin seed
    ("coriander", 170922),    // Spices, coriander seed
    ("curry powder", 170924), // Spices, curry powder
    ("oregano", 171328),      // Spices, oregano, dried
    ("dried oregano", 171328),
    ("garlic powder", 171325), // Spices, garlic powder
    ("onion powder", 171327),  // Spices, onion powder
    ("cinnamon", 171320),      // Spices, cinnamon, ground
    ("ground ginger", 170926), // Spices, ginger, ground
    ("turmeric", 172231),      // Spices, turmeric, ground
    ("nutmeg", 171326),        // Spices, nutmeg, ground
    ("cayenne", 170932),       // Spices, pepper, red or cayenne
    ("cayenne pepper", 170932),
    ("red pepper flake", 170932),
    ("crushed red pepper", 170932),
    ("chili flake", 170932),
    ("dried sage", 170935), // Spices, sage, ground
    // ------------------------------------------------------------ Oils and fats
    ("olive oil", 171413), // Oil, olive, salad or cooking
    ("extra virgin olive oil", 171413),
    ("vegetable oil", 172370), // Oil, vegetable, soybean, refined
    ("neutral oil", 172370),
    ("cooking oil", 172370),
    ("canola oil", 172336), // Oil, canola
    ("sesame oil", 171016), // Oil, sesame, salad or cooking
    ("toasted sesame oil", 171016),
    ("peanut oil", 171410),  // Oil, peanut, salad or cooking
    ("coconut oil", 171412), // Oil, coconut
    ("mayonnaise", 171009),  // Salad dressing, mayonnaise, regular
    ("mayo", 171009),
    // ------------------------------------------------------------ Sauces, vinegars, sweeteners
    ("soy sauce", 174277), // Soy sauce made from soy and wheat (shoyu)
    ("low sodium soy sauce", 172473), // Soy sauce made from soy and wheat (shoyu), low sodium
    ("fish sauce", 174531), // Sauce, fish, ready-to-serve
    ("worcestershire sauce", 171610), // Sauce, worcestershire
    ("hoisin sauce", 172886), // Sauce, hoisin, ready-to-serve
    ("teriyaki sauce", 171167), // Sauce, teriyaki, ready-to-serve
    ("sriracha", 171186),  // Sauce, hot chile, sriracha
    ("hot sauce", 174527), // Sauce, ready-to-serve, pepper or hot
    ("ketchup", 168556),   // Catsup
    ("bbq sauce", 174523), // Sauce, barbecue
    ("barbecue sauce", 174523),
    ("salsa", 174524),   // Sauce, salsa, ready-to-serve
    ("pesto", 171579),   // Sauce, pesto, ready-to-serve, refrigerated
    ("mustard", 172234), // Mustard, prepared, yellow
    ("yellow mustard", 172234),
    ("dijon mustard", 172234),       // stand-in, see the module doc
    ("whole grain mustard", 172234), // stand-in, see the module doc
    ("miso", 172442),                // Miso
    ("white miso", 172442),
    ("tahini", 170189), // Seeds, sesame butter, tahini, from roasted and toasted kernels
    ("peanut butter", 174266), // Peanut butter, smooth style, with salt
    ("coconut milk", 170173), // Nuts, coconut milk, canned
    ("chicken broth", 174536), // Soup, chicken broth, ready-to-serve
    ("chicken stock", 174536),
    ("vegetable broth", 171583), // Soup, vegetable broth, ready to serve
    ("vegetable stock", 171583),
    ("beef broth", 171538), // Soup, beef broth or bouillon canned, ready-to-serve
    ("beef stock", 171538),
    ("vinegar", 172237), // Vinegar, distilled
    ("white vinegar", 172237),
    ("apple cider vinegar", 173469), // Vinegar, cider
    ("cider vinegar", 173469),
    ("red wine vinegar", 172240), // Vinegar, red wine
    ("balsamic vinegar", 172241), // Vinegar, balsamic
    ("rice vinegar", 172237),     // stand-in: Vinegar, distilled (SR has no rice vinegar)
    ("rice wine vinegar", 172237),
    ("white wine", 174837), // Alcoholic beverage, wine, table, white
    ("dry white wine", 174837),
    ("red wine", 173190),    // Alcoholic beverage, wine, table, red
    ("honey", 169640),       // Honey
    ("maple syrup", 169661), // Syrups, maple
    ("sugar", 169655),       // Sugars, granulated
    ("granulated sugar", 169655),
    ("brown sugar", 168833), // Sugars, brown
    // ------------------------------------------------------------ Nuts and seeds
    ("sesame seed", 170150), // Seeds, sesame seeds, whole, dried
    ("almond", 170567),      // Nuts, almonds
    ("sliced almond", 170567),
    ("cashew", 170162),   // Nuts, cashew nuts, raw
    ("walnut", 170187),   // Nuts, walnuts, english
    ("pine nut", 170591), // Nuts, pine nuts, dried
    ("peanut", 172430),   // Peanuts, all types, raw
    ("pepita", 170556),   // Seeds, pumpkin and squash seed kernels, dried
    ("pumpkin seed", 170556),
];

/// Words that say how an ingredient is cut, sized or bought without changing what 100 g of it holds. Unlike the
/// allergen table's list, "dried", "cooked", "canned", "juice", "powder", colours and "low sodium" are not
/// here: they change the food, so they are part of a phrase or the name stays unknown. "Ground" is here, because
/// "ground beef" or "ground ginger" are phrases of their own and win over it.
pub const NEUTRAL: &[&str] = &[
    "a",
    "about",
    "baby",
    "boneless",
    "bunch",
    "chopped",
    "coarse",
    "coarsely",
    "crumbled",
    "cube",
    "cubed",
    "cut",
    "deveined",
    "diced",
    "fillet",
    "fine",
    "finely",
    "florets",
    "floret",
    "for",
    "fresh",
    "freshly",
    "grated",
    "ground",
    "halved",
    "head",
    "heart",
    "into",
    "jumbo",
    "large",
    "leaf",
    "loosely",
    "medium",
    "minced",
    "of",
    "organic",
    "packed",
    "peeled",
    "piece",
    "pitted",
    "quartered",
    "raw",
    "ripe",
    "roughly",
    "shredded",
    "skinless",
    "sliced",
    "small",
    "spear",
    "sprig",
    "stalk",
    "steak",
    "stemmed",
    "strip",
    "the",
    "thin",
    "thinly",
    "torn",
    "trimmed",
    "uncooked",
    "wedge",
    "whole",
];
