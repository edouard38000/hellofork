# The bundled nutrition table

`usda-nutrition.tsv` is what HelloFork works out each recipe's Nutrition Values from (ticket #105,
`crates/hellofork-core/src/nutrition/`). It is a trimmed copy of USDA FoodData Central data: public domain under
CC0 1.0. Credit: U.S. Department of Agriculture, Agricultural Research Service. FoodData Central, fdc.nal.usda.gov.

## What it holds

- 210 foods, 22 KB: only the foods `src/nutrition/names.rs` maps ingredient names to.
- Per food, per 100 g: the nine `Nutrition` nutrients (energy kcal, fat, saturated fat, carbohydrate, sugar,
  dietary fibre, protein in g; cholesterol, sodium in mg). A blank cell means USDA gives no value; the core then
  uses the Agent's figure for that nutrient and labels it "Agent's estimate".
- Per food, gram weights: one cup, tablespoon and teaspoon, one item ("each", with the USDA portion it came from in
  `each_portion`), one garlic clove and one can. Blank when USDA has no such portion.

The rules for each column (nutrient ids, values that are zero by definition, which portion is "each", can weights)
are in the doc comments of `src/nutrition/build.rs`.

## Source files

Downloaded from <https://fdc.nal.usda.gov/download-datasets> on 2026-12-01:

| Dataset | File | sha256 |
|---|---|---|
| SR Legacy (April 2018) | `FoodData_Central_sr_legacy_food_csv_2018-04.zip` | `b80817294b8850530aaedf2e515c02593b1824f763a0ff356e5c2081643e6fd0` |
| Foundation Foods (April 2026) | `FoodData_Central_foundation_food_csv_2026-04-30.zip` | `70457ee9d9342f43bda2010318c85f04210c689fdeb9cd2da4c513b0e8dbc655` |

The newer Foundation Foods download listed on that page, `FoodData_Central_foundation_food_csv_2026-10-29.zip`,
holds no `food.csv`, `food_nutrient.csv` or `food_portion.csv`, so the April 2026 release is the one used.

Every food in the table today is an SR Legacy food. Foundation Foods rows were compared and left out: most of the
ones HelloFork needs lack saturated fat, sugar, fibre or cholesterol (for example canned beans and top sirloin),
which would turn those figures into the Agent's estimate. The builder reads both downloads, so a Foundation food
can be named in `names.rs` by its fdc_id whenever it is the better row.

## Rebuilding it

```bash
unzip FoodData_Central_sr_legacy_food_csv_2018-04.zip -d fdc/sr
unzip FoodData_Central_foundation_food_csv_2026-04-30.zip -d fdc/foundation
cargo run -p hellofork-core --bin hellofork-dev -- usda-table \
  fdc/sr/FoodData_Central_sr_legacy_food_csv_2018-04 \
  fdc/foundation/FoodData_Central_foundation_food_csv_2026-04-30 \
  > crates/hellofork-core/data/usda-nutrition.tsv
```

The output is deterministic (rows sorted by fdc_id). After a deliberate change (a new name in `names.rs`, a new
hint, a new USDA release), update the fingerprint in `tests/it/nutrition.rs` (`table_fingerprint`); the pinned
per-100 g values in `pinned_table_values` change only if USDA's numbers for those foods do.
