//! Which bundled price ([`super::TABLE_TSV`]) each food of the nutrition table (`crate::nutrition::names`, by
//! USDA `fdc_id`) costs, and the package a store sells it in (the Box counts whole packages).
//!
//! A food is priced from its own BLS or ERS row where one exists; otherwise from its category's row, marked
//! "stand-in" (chicken thighs at BLS's bone-in legs price, every cheese at natural cheddar, herbs and aromatics at
//! the median ERS fresh-vegetable price, grains at BLS's pasta). A food left out has no public US average price
//! (fish and seafood, tofu, nuts, oils, spices, sauces, broths): HelloFork can't price it, and a figure that
//! needs it says "partial estimate".
//!
//! Packages are HelloFork's own typical US shelf sizes (a 1 lb tray of meat, a dozen eggs, a half gallon of
//! milk, an 8 oz block of cheese, a 15 oz can of beans), or one item for produce sold one by one.

use super::Pack;

/// One pound in grams.
pub const LB: f64 = 453.592_37;
/// One ounce in grams.
pub const OZ: f64 = 28.349_523_125;

const HALF_LB: Pack = Pack::Grams(8.0 * OZ);
/// A bunch of fresh herbs, a head of garlic, a knob of ginger: 2 oz.
const BUNCH: Pack = Pack::Grams(2.0 * OZ);
const BAG_5OZ: Pack = Pack::Grams(5.0 * OZ);
const BOX_6OZ: Pack = Pack::Grams(6.0 * OZ);
const BAG_12OZ: Pack = Pack::Grams(12.0 * OZ);
const TWO_LB: Pack = Pack::Grams(2.0 * LB);
/// A half gallon of milk: 8 cups of 244 g (USDA's cup of milk).
const HALF_GALLON: Pack = Pack::Grams(8.0 * 244.0);
/// A dozen large eggs of 50 g (USDA's large egg).
const DOZEN: Pack = Pack::Grams(600.0);
/// A 15 oz can of beans.
const CAN_15OZ: Pack = Pack::Can(15.0 * OZ);

/// Food (fdc_id) → price row and package. Every price row named here is in the bundled table, and every food is
/// in the nutrition table (tests check both).
pub const FOODS: &[(u32, &str, Pack)] = &[
    // ------------------------------------------------------------ Poultry
    (171052, "bls:FF1101", Pack::Lb), // chicken (meat only): boneless breast price
    (171077, "bls:FF1101", Pack::Lb), // chicken breast
    (173627, "bls:706212", Pack::Lb), // chicken thigh: stand-in, chicken legs bone-in
    (172390, "bls:706212", Pack::Lb), // chicken wing: stand-in, chicken legs bone-in
    (171116, "bls:FF1101", Pack::Lb), // ground chicken: stand-in, boneless breast
    (171505, "bls:FF1101", Pack::Lb), // ground turkey: stand-in, boneless breast
    // ------------------------------------------------------------ Meat
    (171796, "bls:703112", Pack::Lb), // ground beef 85/15
    (174036, "bls:703111", Pack::Lb), // ground beef 80/20: ground chuck
    (174030, "bls:703113", Pack::Lb), // ground beef 90/10: lean and extra lean
    (173110, "bls:703113", Pack::Lb), // ground beef 93/7: lean and extra lean
    (171804, "bls:703613", Pack::Lb), // sirloin
    (168609, "bls:FC3101", Pack::Lb), // flank steak: all beef steaks
    (167902, "bls:FD4101", Pack::Lb), // ground pork: all other pork
    (168249, "bls:FD4101", Pack::Lb), // pork tenderloin: all other pork
    (168263, "bls:704212", Pack::Lb), // pork chop, boneless
    (168277, "bls:704111", BAG_12OZ), // bacon
    (171631, "bls:FD4101", Pack::Lb), // italian sausage: all other pork
    (173859, "bls:FD4101", Pack::Lb), // chorizo: all other pork
    // ------------------------------------------------------------ Eggs and dairy
    (171287, "bls:708111", DOZEN),               // egg
    (173430, "bls:FS1101", Pack::Lb),            // butter, unsalted
    (173410, "bls:FS1101", Pack::Lb),            // butter, salted
    (171265, "bls:709112", HALF_GALLON),         // whole milk
    (171267, "bls:FJ1101", HALF_GALLON),         // 2% milk
    (170859, "bls:FJ4101", HALF_LB),             // heavy cream: stand-in, yogurt
    (171257, "bls:FJ4101", HALF_LB),             // sour cream: stand-in, yogurt
    (171284, "bls:FJ4101", HALF_LB),             // yogurt
    (171304, "bls:FJ4101", HALF_LB),             // greek yogurt
    (173418, "bls:710212", HALF_LB),             // cream cheese: stand-in, cheddar
    (173414, "bls:710212", HALF_LB),             // cheddar
    (171247, "bls:710212", HALF_LB),             // parmesan: stand-in, cheddar
    (170845, "bls:710212", HALF_LB),             // mozzarella: stand-in, cheddar
    (173420, "bls:710212", HALF_LB),             // feta (and halloumi): stand-in, cheddar
    (170844, "bls:710212", HALF_LB),             // monterey jack: stand-in, cheddar
    (170851, "bls:710212", HALF_LB),             // ricotta: stand-in, cheddar
    (173435, "bls:710212", HALF_LB),             // goat cheese: stand-in, cheddar
    (168410, "ers:green-peas-frozen", BAG_12OZ), // edamame: stand-in, frozen green peas
    // ------------------------------------------------------------ Grains, pasta, bread
    (168877, "bls:701312", Pack::Lb), // white rice
    (169703, "bls:701312", Pack::Lb), // brown rice: stand-in, white rice
    (169736, "bls:701322", Pack::Lb), // pasta
    (169731, "bls:701322", Pack::Lb), // egg noodles: stand-in, pasta
    (168906, "bls:701322", Pack::Lb), // soba: stand-in, pasta
    (169742, "bls:701322", Pack::Lb), // rice noodles: stand-in, pasta
    (169699, "bls:701322", Pack::Lb), // couscous: stand-in, pasta
    (168874, "bls:701322", Pack::Lb), // quinoa: stand-in, pasta
    (170688, "bls:701322", Pack::Lb), // bulgur: stand-in, pasta
    (170284, "bls:701322", Pack::Lb), // barley: stand-in, pasta
    (173904, "bls:701322", Pack::Lb), // oats: stand-in, pasta
    (168894, "bls:701111", Pack::Lb), // flour
    (169698, "bls:701111", Pack::Lb), // cornstarch: stand-in, flour
    (174924, "bls:702111", Pack::Lb), // white bread
    (172675, "bls:702111", Pack::Lb), // french bread, baguette: stand-in, white bread
    (172796, "bls:702111", Pack::Lb), // hamburger buns: stand-in, white bread
    (174915, "bls:702111", Pack::Lb), // pita: stand-in, white bread
    (171845, "bls:702111", Pack::Lb), // naan: stand-in, white bread
    (175036, "bls:702111", Pack::Lb), // corn tortillas: stand-in, white bread
    (175037, "bls:702111", Pack::Lb), // flour tortillas: stand-in, white bread
    (175063, "bls:702111", Pack::Lb), // english muffins: stand-in, white bread
    (174928, "bls:702111", Pack::Lb), // breadcrumbs: stand-in, white bread
    (169655, "bls:715211", Pack::Lb), // sugar
    (168833, "bls:715211", Pack::Lb), // brown sugar: stand-in, white sugar
    // ------------------------------------------------------------ Beans and lentils
    (172420, "ers:lentils", Pack::Lb),
    (174284, "ers:lentils", Pack::Lb),      // red lentils
    (173800, "ers:canned-beans", CAN_15OZ), // chickpeas
    (174285, "ers:canned-beans", CAN_15OZ), // kidney beans
    (174286, "ers:canned-beans", CAN_15OZ), // pinto beans
    (175188, "ers:canned-beans", CAN_15OZ), // black beans
    (175204, "ers:canned-beans", CAN_15OZ), // white beans
    // ------------------------------------------------------------ Vegetables
    (170000, "ers:onions", Pack::Each),
    (170393, "ers:carrots", Pack::Each),
    (170379, "ers:broccoli", Pack::Lb),
    (169986, "ers:cauliflower", Pack::Each),
    (169988, "ers:celery", Pack::Lb),
    (169975, "ers:cabbage-green", TWO_LB),
    (169977, "ers:cabbage-red", TWO_LB),
    (168409, "ers:cucumbers", Pack::Each),
    (170427, "ers:green-peppers", Pack::Each),
    (170108, "ers:red-peppers", Pack::Each),
    (169383, "ers:red-peppers", Pack::Each), // yellow bell pepper: stand-in, red peppers
    (169291, "ers:zucchini", Pack::Each),
    (169295, "ers:butternut-squash", TWO_LB),
    (168482, "ers:sweet-potatoes", Pack::Each),
    (168462, "ers:spinach", BAG_5OZ),
    (168421, "ers:kale", HALF_LB),
    (168434, "ers:mushrooms", HALF_LB), // cremini
    (169251, "ers:mushrooms", HALF_LB), // white mushrooms
    (169242, "ers:mushrooms", HALF_LB), // shiitake: stand-in, mushrooms
    (169255, "ers:mushrooms", HALF_LB), // portabella: stand-in, mushrooms
    (168389, "ers:asparagus", Pack::Lb),
    (171705, "ers:avocados", Pack::Each),
    (170383, "ers:brussels-sprouts", Pack::Lb),
    (169961, "ers:green-beans", Pack::Lb),
    (169998, "ers:corn", Pack::Lb),
    (168400, "ers:corn-frozen", Pack::Lb),
    (170016, "ers:green-peas-frozen", Pack::Lb),
    (170027, "bls:712112", Pack::Each), // russet potatoes
    (170028, "bls:712112", Pack::Each), // potatoes
    (170029, "bls:712112", Pack::Lb),   // red potatoes
    (170457, "bls:712311", Pack::Each), // tomatoes
    (169247, "bls:FL2101", Pack::Each), // romaine
    (169248, "bls:712211", Pack::Grams(1.5 * LB)), // iceberg lettuce, a head
    (170051, "ers:tomatoes-canned", Pack::Can(14.5 * OZ)), // canned diced tomatoes
    (170054, "ers:tomatoes-canned", Pack::Can(8.0 * OZ)), // tomato sauce
    (170459, "ers:tomatoes-canned", Pack::Can(6.0 * OZ)), // tomato paste
    (170501, "ers:tomatoes-canned", Pack::Can(28.0 * OZ)), // crushed tomatoes
    (169094, "ers:olives", BOX_6OZ),
    // Aromatics, herbs and other fresh vegetables: stand-in, the median ERS fresh-vegetable price.
    (169230, "ers:fresh-produce", BUNCH), // garlic, a head
    (169231, "ers:fresh-produce", BUNCH), // ginger, a knob
    (170005, "ers:fresh-produce", Pack::Grams(100.0)), // scallions, a bunch
    (170499, "ers:fresh-produce", Pack::Grams(3.0 * OZ)), // shallots
    (168576, "ers:fresh-produce", Pack::Each), // jalapeno
    (170106, "ers:fresh-produce", Pack::Each), // red chili
    (169228, "ers:fresh-produce", Pack::Each), // eggplant
    (168573, "ers:fresh-produce", BUNCH), // lemongrass
    (169387, "ers:fresh-produce", BAG_5OZ), // arugula
    (170390, "ers:fresh-produce", Pack::Lb), // bok choy
    (170010, "ers:fresh-produce", HALF_LB), // snap peas
    (169997, "ers:fresh-produce", BUNCH), // cilantro
    (170416, "ers:fresh-produce", BUNCH), // parsley
    (172232, "ers:fresh-produce", BUNCH), // basil
    (172233, "ers:fresh-produce", BUNCH), // dill
    (169994, "ers:fresh-produce", BUNCH), // chives
    (173470, "ers:fresh-produce", BUNCH), // thyme
    (173473, "ers:fresh-produce", BUNCH), // rosemary
    (173475, "ers:fresh-produce", BUNCH), // mint
    // ------------------------------------------------------------ Fruit
    (167746, "bls:711412", Pack::Each),        // lemons
    (168155, "ers:fresh-produce", Pack::Each), // limes: stand-in, fresh vegetables (no lime row)
    (169097, "bls:711311", Pack::Each),        // oranges
    (171688, "ers:apples", Pack::Each),
    (168203, "ers:apples", Pack::Each), // granny smith
    (168177, "ers:pears", Pack::Each),  // asian pear: stand-in, pears
    (169910, "ers:mangoes", Pack::Each),
    (169928, "ers:peaches", Pack::Each),
    (169124, "ers:pineapple", Pack::Grams(3.5 * LB)), // a whole pineapple
    (168165, "ers:raisins", BOX_6OZ),
    (171723, "ers:cranberries-dried", BOX_6OZ),
];

/// Category fallbacks for an ingredient name the nutrition table doesn't know: its last word (singular), and the
/// food it is priced and weighed as ("Pepper jack cheese" as cheddar, "Cannellini beans" as canned black beans).
pub const CATEGORIES: &[(&str, u32)] = &[
    ("cheese", 173414),
    ("steak", 168609),
    ("sausage", 171631),
    ("bean", 175188),
    ("mushroom", 169251),
    ("pasta", 169736),
    ("noodle", 169736),
    ("bread", 174924),
    ("bun", 172796),
    ("roll", 172796),
    ("tortilla", 175037),
    ("lettuce", 169247),
    ("rice", 168877),
    ("potato", 170028),
    ("tomato", 170457),
    ("onion", 170000),
    ("squash", 169295),
];
