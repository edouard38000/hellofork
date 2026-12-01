# The bundled price table

`us-prices.tsv` is what HelloFork works out its Price estimates from (ticket #107, `crates/hellofork-core/src/prices/`):
typical US retail prices from two public-domain U.S. government sources. HelloFork never reads a price from
Instacart, so every figure on screen is called an estimate, and Instacart shows the real total.

Credit: U.S. Bureau of Labor Statistics, Average Price Data (CPI), U.S. city average; U.S. Department of
Agriculture, Economic Research Service, Fruit and Vegetable Prices. Both are U.S. government works in the public
domain.

## What it holds

62 rows, one per price. Columns:

- `source`: `bls:<item code>` (the BLS series `APU0000<item code>`) or `ers:<name>`.
- `usd`: the price in US dollars for `basis`.
- `grams`: what `basis` weighs (a pound is 453.592 g; a dozen eggs 600 g, 12 × USDA's 50 g large egg; a gallon of
  milk 3904 g, 16 cups × USDA's 244 g; 8 oz of yogurt 226.796 g).
- `basis`: `lb`, `dozen`, `gallon` or `8 oz`.
- `period`: the months averaged (BLS) or the year (ERS).
- `item`: the source's own item name, or how a derived row was made.

`src/prices/foods.rs` says which row prices each food of the nutrition table (`data/USDA.md`) and the package a
store sells it in (a pound, one item, a 15 oz can, a bunch...). A food with no public price (fish and seafood,
lamb, tofu, nuts and seeds, oils, spices, sauces, broths, vinegars, wine, honey, mayonnaise, nut butters, miso,
pickles, citrus juice...) has no row: a recipe using it gets a "partial estimate". Some foods use a close stand-in,
said in a comment on their line (brown rice priced as white rice, ground turkey as boneless chicken breast).

## Source files

Downloaded on 2026-12-01.

| Source | URL | sha256 |
|---|---|---|
| BLS Average Price Data, all current series | <https://download.bls.gov/pub/time.series/ap/ap.data.0.Current> | `01f1be68b3038fca8fe8646618e17ae6020b185e99dba80f61c5442ddf5717bb` |
| USDA ERS Vegetables, 2023 (CSV) | <https://www.ers.usda.gov/media/6240/all-vegetables-average-prices-csv-format.csv> | `e318fb998dba61b00936806ba4e380a53a6367542a4f203793343ed4f7e1570a` |
| USDA ERS Fruit, 2023 (CSV) | <https://www.ers.usda.gov/media/6210/all-fruits-average-prices-csv-format.csv> | `510c2591d048ae44ad9e987c16efbe413bd47f418fde27020222d4fb5a39b883` |

Item names for the BLS codes are in <https://download.bls.gov/pub/time.series/ap/ap.item>.

## How each row was made

- **BLS**: the U.S. city average (area `0000`) series, the mean of its last 12 published monthly values. For most
  items those are November 2025 to October 2026; a series with gaps uses its last 12 published months, and the
  `period` column says which. Months with no value (`-`) are skipped, never counted as zero. BLS no longer
  publishes several produce series (onions, peppers, broccoli...), so those come from ERS.
- **ERS**: the `RetailPrice` per pound of the fresh, canned, frozen or dried form named in `item`, from the 2023
  files (the latest ERS publishes). Two derived rows:
  - `ers:fresh-produce`: the median retail price per pound of the 42 fresh vegetable rows, for fresh herbs and
    other fresh produce with no row of its own;
  - `ers:canned-beans`: the mean of the canned black, blackeye, great northern, kidney, lima, navy and pinto bean
    rows.

## Updating it

Fetch the files again, redo the rows the same way, check the new sha256 sums in here, then update the pinned
figures in `tests/it/prices.rs` (`the_price_table_is_pinned`, and the hand-checked known answers if one of their
prices moved) and the fixtures' figures (`UPDATE_FIXTURE_PRICES=1 cargo test -p hellofork-core --test it prices`
writes the core's figures to `target/fixture-prices.json`). A changed price that isn't carried through fails those
tests on purpose.
