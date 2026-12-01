# Ingredient, dish and tool icons

HelloFork's ingredient icons, the pieces of its drawn dish pictures (ticket #104) and the cooking tools of its Step
pictures (ticket #148). They come from
**Noto Emoji** by Google (https://github.com/googlefonts/noto-emoji), whose image resources are under the
Apache License, version 2.0: the full text is in `LICENSE` next to this file. A few foods Noto has no emoji for are
drawn for HelloFork in the same style (see "Drawn for HelloFork" below), and so are four cooking tools Noto has no
emoji for.

- Source: `2D/svg/` at commit `99701e07d3d1fe1bdbcdb14964547f0fd592966f` of googlefonts/noto-emoji.
- Modified by HelloFork: each file is renamed after the icon name the core uses (`crates/hellofork-core/src/pictures.rs`),
  and cleaned for size: the XML declaration, DOCTYPE, comments and Adobe Illustrator metadata are removed,
  whitespace is collapsed and coordinates are rounded to two decimals. The drawings are otherwise unchanged, except
  two tools (ticket #148): `frying_pan.svg` is Noto's frying pan with its egg taken out, and `pot.svg` Noto's pot of
  food with the food taken out and the broth coloured as water. One food is changed too (ticket #154):
  `cauliflower.svg` is Noto's broccoli with its florets recoloured cream and its stalk a paler green. Three more
  are recoloured in ticket #158: `red_bell_pepper.svg`, `yellow_bell_pepper.svg` and `orange_bell_pepper.svg` are
  Noto's green bell pepper with its body in that colour and its stem a green one.
- Total size: about 370 KB for 104 icons (ticket #148 added 12 tool icons, about 20 KB; ticket #154 added 8 food
  icons, about 11 KB; ticket #158 added 6 food icons, about 11.8 KB; ticket #164 added 3 food icons, about 3.3 KB). The core test `pictures::the_bundled_icons_match_the_table_and_ship_their_licence`
  checks there is one file per icon in the core's table, and that no file holds a script or an outside link.

Which name a food word gets is the core's job (`crate::pictures::icon`); `jar` is the generic icon for an
ingredient the table doesn't know, and `plate` the picture of a dish whose title names nothing known.

| Icon | Noto Emoji source file | Colour the dish card takes from it |
|---|---|---|
| `taco.svg` | `emoji_u1f32e.svg` | `#f2b544` |
| `burrito.svg` | `emoji_u1f32f.svg` | `#e8c27a` |
| `burger.svg` | `emoji_u1f354.svg` | `#c9803c` |
| `pizza.svg` | `emoji_u1f355.svg` | `#e5553b` |
| `soup.svg` | `emoji_u1f372.svg` | `#d9733f` |
| `curry.svg` | `emoji_u1f35b.svg` | `#e0a030` |
| `salad.svg` | `emoji_u1f957.svg` | `#6fb04a` |
| `stir_fry.svg` | `emoji_u1f958.svg` | `#d98a3a` |
| `sandwich.svg` | `emoji_u1f96a.svg` | `#e3b26a` |
| `dumpling.svg` | `emoji_u1f95f.svg` | `#e9d7b4` |
| `kebab.svg` | `emoji_u1f959.svg` | `#c98a4b` |
| `fries.svg` | `emoji_u1f35f.svg` | `#f2c14e` |
| `sushi.svg` | `emoji_u1f363.svg` | `#f08a6c` |
| `plate.svg` | `emoji_u1f37d.svg` | `#b9c4cc` |
| `chicken.svg` | `emoji_u1f357.svg` | `#d8924a` |
| `beef.svg` | `emoji_u1f969.svg` | `#c2463c` |
| `meat.svg` | `emoji_u1f356.svg` | `#b5603d` |
| `ground_meat.svg` | drawn for HelloFork | `#c8534a` |
| `bacon.svg` | `emoji_u1f953.svg` | `#d0574a` |
| `sausage.svg` | `emoji_u1f32d.svg` | `#c66a3e` |
| `fish.svg` | `emoji_u1f41f.svg` | `#5b9bd5` |
| `shrimp.svg` | `emoji_u1f990.svg` | `#f08a5d` |
| `crab.svg` | `emoji_u1f980.svg` | `#e2553e` |
| `egg.svg` | `emoji_u1f95a.svg` | `#f3d58a` |
| `fried_egg.svg` | `emoji_u1f373.svg` | `#f5c542` |
| `beans.svg` | `emoji_u1fad8.svg` | `#b5653f` |
| `tofu.svg` | drawn for HelloFork | `#c9b07a` |
| `tempeh.svg` | drawn for HelloFork | `#c99a52` |
| `cheese.svg` | `emoji_u1f9c0.svg` | `#f4c542` |
| `rice.svg` | `emoji_u1f35a.svg` | `#e9e4d4` |
| `pasta.svg` | `emoji_u1f35d.svg` | `#e8b04a` |
| `noodles.svg` | `emoji_u1f35c.svg` | `#e9b25c` |
| `bread.svg` | `emoji_u1f35e.svg` | `#d39a55` |
| `flatbread.svg` | `emoji_u1fad3.svg` | `#e2b878` |
| `potato.svg` | `emoji_u1f954.svg` | `#c7955b` |
| `sweet_potato.svg` | `emoji_u1f360.svg` | `#c85e4a` |
| `carrot.svg` | `emoji_u1f955.svg` | `#ef7d2f` |
| `broccoli.svg` | `emoji_u1f966.svg` | `#4f9a3a` |
| `cauliflower.svg` | `emoji_u1f966.svg` (recoloured cream) | `#e8dcb8` |
| `tomato.svg` | `emoji_u1f345.svg` | `#e2412f` |
| `cucumber.svg` | `emoji_u1f952.svg` | `#6aa84f` |
| `zucchini.svg` | drawn for HelloFork | `#2e6b2a` |
| `yellow_squash.svg` | drawn for HelloFork | `#f2b90f` |
| `butternut_squash.svg` | drawn for HelloFork | `#e9b464` |
| `pumpkin.svg` | drawn for HelloFork | `#f48a1f` |
| `bell_pepper.svg` | `emoji_u1fad1.svg` | `#4caf50` |
| `red_bell_pepper.svg` | `emoji_u1fad1.svg` (recoloured red) | `#e53935` |
| `yellow_bell_pepper.svg` | `emoji_u1fad1.svg` (recoloured yellow) | `#fdd835` |
| `orange_bell_pepper.svg` | `emoji_u1fad1.svg` (recoloured orange) | `#fb8c00` |
| `leafy_greens.svg` | `emoji_u1f96c.svg` | `#63a844` |
| `peas.svg` | `emoji_u1fadb.svg` | `#7cb342` |
| `green_beans.svg` | drawn for HelloFork | `#6fa83a` |
| `corn.svg` | `emoji_u1f33d.svg` | `#f2c230` |
| `mushroom.svg` | `emoji_u1f344_200d_1f7eb.svg` | `#a47551` |
| `eggplant.svg` | `emoji_u1f346.svg` | `#7b4f9d` |
| `avocado.svg` | `emoji_u1f951.svg` | `#8bbf4b` |
| `olive.svg` | `emoji_u1fad2.svg` | `#7c8c3a` |
| `onion.svg` | `emoji_u1f9c5.svg` | `#c58ab0` |
| `scallions.svg` | drawn for HelloFork | `#66bb6a` |
| `apple.svg` | `emoji_u1f34e.svg` | `#d9402f` |
| `green_apple.svg` | `emoji_u1f34f.svg` | `#87c244` |
| `pear.svg` | `emoji_u1f350.svg` | `#b9c94a` |
| `orange.svg` | `emoji_u1f34a.svg` | `#f39a2b` |
| `pineapple.svg` | `emoji_u1f34d.svg` | `#f2c94c` |
| `mango.svg` | `emoji_u1f96d.svg` | `#f6a93b` |
| `peach.svg` | `emoji_u1f351.svg` | `#f4a27a` |
| `strawberry.svg` | `emoji_u1f353.svg` | `#e23e4f` |
| `blueberries.svg` | `emoji_u1fad0.svg` | `#4a5fb5` |
| `grapes.svg` | `emoji_u1f347.svg` | `#8c4f9f` |
| `banana.svg` | `emoji_u1f34c.svg` | `#f5d547` |
| `coconut.svg` | `emoji_u1f965.svg` | `#8d6748` |
| `cherries.svg` | `emoji_u1f352.svg` | `#c62f3a` |
| `milk.svg` | `emoji_u1f95b.svg` | `#e8eef2` |
| `yogurt.svg` | drawn for HelloFork | `#64b5f6` |
| `garlic.svg` | `emoji_u1f9c4.svg` | `#e9e0cf` |
| `ginger.svg` | `emoji_u1fada.svg` | `#d6a55c` |
| `herbs.svg` | `emoji_u1f33f.svg` | `#5fa04e` |
| `chili.svg` | `emoji_u1f336.svg` | `#d83a2e` |
| `lemon.svg` | `emoji_u1f34b.svg` | `#f5d33f` |
| `lime.svg` | `emoji_u1f34b_200d_1f7e9.svg` | `#8cc63f` |
| `butter.svg` | `emoji_u1f9c8.svg` | `#f6dc7c` |
| `honey.svg` | `emoji_u1f36f.svg` | `#e8a83a` |
| `nuts.svg` | `emoji_u1f95c.svg` | `#c99a5b` |
| `grain.svg` | `emoji_u1f33e.svg` | `#d9b860` |
| `flour.svg` | drawn for HelloFork | `#d9bc8f` |
| `spice.svg` | `emoji_u1f9c2.svg` | `#c9c3bb` |
| `sugar.svg` | drawn for HelloFork | `#f48fb1` |
| `sauce.svg` | `emoji_u1fad7.svg` | `#a9773f` |
| `oil.svg` | drawn for HelloFork | `#e9b92c` |
| `vinegar.svg` | drawn for HelloFork | `#d9963f` |
| `water.svg` | `emoji_u1f4a7.svg` | `#5ab0e6` |
| `jar.svg` | `emoji_u1fad9.svg` | `#b8c6cc` |
| `frying_pan.svg` | `emoji_u1f373.svg` (egg taken out) | `#6c6d6f` |
| `pot.svg` | `emoji_u1f372.svg` (food taken out, water in) | `#6a6e70` |
| `bowl.svg` | `emoji_u1f963.svg` | `#64b5f6` |
| `knife.svg` | `emoji_u1f52a.svg` | `#b0b0b0` |
| `spoon.svg` | `emoji_u1f944.svg` | `#bdbdbd` |
| `fire.svg` | `emoji_u1f525.svg` | `#ff7043` |
| `steam.svg` | `emoji_u1f4a8.svg` | `#b3e0f2` |
| `timer.svg` | `emoji_u23f2.svg` | `#b2dfe6` |
| `oven.svg` | drawn for HelloFork | `#dadce0` |
| `cutting_board.svg` | drawn for HelloFork | `#dda263` |
| `whisk.svg` | drawn for HelloFork | `#90a4ae` |
| `grill.svg` | drawn for HelloFork | `#37474f` |

## Drawn for HelloFork

Unicode has no emoji for tofu or tempeh, and no licence-compatible emoji set draws them (Noto Emoji, Twemoji, Fluent
Emoji and OpenMoji were checked in ticket #141), so these two were drawn for HelloFork in Noto's flat style: soft-cornered
blocks with a lighter top and darker sides. They are original work under HelloFork's own MIT licence (the `LICENSE` at
the repository's root), not part of Noto Emoji.

- `tofu.svg`: a white block of tofu with two cubes cut from it.
- `tempeh.svg`: a tan cake of tempeh, whole soybeans pressed into its top and cut beans on its sides, with a slice in front.

### Green beans, oil, vinegar, yogurt, flour and scallions (ticket #154)

Noto Emoji has none of these six foods. It has a pea pod but no green bean. Its pouring liquid (`sauce.svg`) reads as
neither oil nor vinegar, its glass of milk reads as milk rather than yogurt, its sheaf of wheat is wrong for cornstarch,
and its onion is a brown bulb, not green onions. So these six were drawn for HelloFork in the same flat style, under
the same MIT licence and with no meal-kit service content. Together they are about 5 KB.

- `green_beans.svg`: three long, slender green beans side by side, a lighter top and darker underside, stem tips at
  one end.
- `oil.svg`: a glass bottle with a cork, golden oil inside and a cream label with an oil drop on it. Every oil uses it
  (olive, vegetable, sesame).
- `vinegar.svg`: a round glass cruet with a glass stopper, half full of amber vinegar. Every vinegar uses it (rice,
  cider, wine, balsamic).
- `yogurt.svg`: an open white pot with a blue band, a dollop of yogurt on top and a spoon in it. Yogurt, sour cream,
  crema, crème fraîche, tzatziki and raita use it.
- `flour.svg`: an open kraft-paper bag heaped with white powder, a plain label on its front. Flour and cornstarch use it.
- `scallions.svg`: a bunch of green onions, long green tops fanning out of white bulbs tied with a band, roots below.
  Scallions, green and spring onions and chives use it; a leek row does too, as a lookalike kept off Dish pictures.

### Zucchini, ground meat and sugar (ticket #158)

Noto Emoji has none of these three foods. Its cucumber is not a zucchini, its poultry leg, steak and meat on the bone
are whole cuts, not mince, and its salt shaker is not sugar. So these three were drawn for HelloFork in the same flat
style, under the same MIT licence and with no meal-kit service content. Together they are about 4 KB.

- `zucchini.svg`: a whole zucchini on a slant, dark green with paler stripes and specks and a woody stem, and a round
  slice in front showing its pale flesh and seeds. Zucchini and courgette use it.
- `ground_meat.svg`: a white tray heaped with red mince, its strands drawn in lighter and darker curls. Ground or
  minced beef, turkey, pork, chicken and lamb use it, and so does a Recipe's main protein on its Dish picture when
  the Recipe uses that meat ground ("turkey" with "Ground turkey" in its ingredients).
- `sugar.svg`: a pink bowl heaped with sparkling white sugar, two sugar cubes in front. White, brown, powdered and
  other sugars use it. Like the salt shaker, it never goes on a Dish picture.

### Yellow squash, butternut squash and pumpkin (ticket #164)

Noto Emoji has no squash. Its only pumpkin is a carved jack-o'-lantern, and its roasted sweet potato, which these
foods drew as before, is not a squash. So these three were drawn for HelloFork in the same flat style, under the
same MIT licence and with no meal-kit service content. Together they are about 3.3 KB.

- `yellow_squash.svg`: a yellow crookneck squash, its bulb lying on its side and its neck curling up to a green
  stem, a lighter top and a darker underside, with a round slice in front showing its pale flesh and seeds. Yellow,
  summer and crookneck squash use it, and a store's "Squash, Yellow".
- `butternut_squash.svg`: a whole tan butternut on a slant, and a half beside it showing its orange flesh and the
  seeds in its bulb. Butternut uses it, and so does a bare "squash" (acorn, spaghetti, kabocha, delicata), as a lookalike kept
  off Dish pictures.
- `pumpkin.svg`: a round orange pumpkin, its ribs in lighter and darker orange, a green stem and a curled leaf.
  Pumpkin and pumpkin purée use it; pumpkin seeds, pepitas and pumpkin spice stay the spice.

### Cooking tools (ticket #148)

The Step pictures draw the tool a step names. Noto Emoji has a frying pan, a pot, a bowl and a knife but no oven, sheet
pan, cutting board, whisk or grill, so these four were drawn for HelloFork in Noto's flat colour style (soft corners,
a lighter top, a darker base, no outlines). They are original work under HelloFork's own MIT licence (the `LICENSE` at
the repository's root), not part of Noto Emoji, and hold no meal-kit service content. Together they are under 3 KB.

- `oven.svg`: a grey oven seen from the front, its control strip with knobs on top and a sheet pan in the lit window.
- `cutting_board.svg`: a wooden cutting board with a handle, a hole in it and wood grain; the screens put Noto's knife on it.
- `whisk.svg`: a balloon whisk on a slant, steel wires and a dark handle.
- `grill.svg`: a kettle barbecue from the side, its grate over flames, on three legs.

Noto's fork and knife is not added: a "Serve" or "Plate" step draws the Recipe's own Dish picture instead.
