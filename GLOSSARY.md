# HelloFork glossary

The words for HelloFork, this episode's copy of a US meal-kit service. Filled by the orchestrator during `grill-with-docs`; type names in
`src/contract.ts` use the same words. One entry per term:

<!--
**Term**:
One or two sentences: what it is in the app being cloned.
_Avoid_: synonyms we don't use
-->

**Plan**:
What the customer picks before the menu: their preferences, how many people they cook for, and how many recipes per week.
_Avoid_: subscription, package

**Menu**:
The set of recipes offered for one week, from which the customer picks their recipes.
_Avoid_: catalogue, feed

**Box**:
The recipes the customer picked for one week, with every ingredient combined and scaled to the plan's number of people.
_Avoid_: basket, order (an Order is what the Box becomes at the store)

**Pantry item**:
An ingredient the customer is assumed to have at home (salt, pepper, oil and the like). It shows on the recipe and in the Box but stays out of the cart unless the customer adds it.
_Avoid_: staple, basic

**Store**:
The Instacart retailer that fills the customer's cart, picked from the ones that deliver to their address and remembered.
_Avoid_: retailer, shop, supermarket

**Order**:
Sending a Box to the Store: the cart is filled and the customer gets a link to check out and pay on Instacart. The app itself never takes payment.
_Avoid_: checkout, purchase

**Agent**:
The AI the person already uses on their computer (Claude Code, Codex or Gemini CLI). HelloFork asks it to write recipes, read recipe videos and, when it can reach Instacart, fill the cart.
_Avoid_: model, assistant, bot

**Phone companion**:
HelloFork opened on the person's phone over their home Wi-Fi, from a QR code on the desktop. It shows the same screens, and orders go through the desktop's Agent.
_Avoid_: mobile app

**Video import**:
Turning a recipe video link (Reel, TikTok, Short) into a recipe on the person's menu, written by their Agent.
_Avoid_: ingest, scrape

**Cookbook**:
The recipes the person keeps, on this computer only: the ones they saved from a Menu and every recipe they imported from a video. A kept recipe can be rated and put on any later week. A card saved from a Menu stays in the Cookbook when its Menu is written anew or the card is swapped out.
_Avoid_: favourites, saved recipes, library

**Rating**:
The person's 1 to 5 stars for a recipe they cooked, given on Cook's last screen, the Recipe page or Past weeks. It stays when the recipe leaves the Cookbook. The Agent's Menu prompt hears the high and low ones, and a recipe rated 1 or 2 never comes back on a new Menu.
_Avoid_: review, score, like

**Price estimate**:
What a Box, a serving or a Recipe probably costs at the Store, worked out by HelloFork from typical prices, never read from Instacart. It is always shown as an estimate; the real total is the one Instacart shows at checkout. The core works it out from public US average prices bundled with the app (BLS, USDA ERS), leaving Pantry items out. A **partial estimate** is one that leaves out something HelloFork has no public price for (fish, oils, spices, sauces...).
_Avoid_: price, cost (alone)

**Similar recipes**:
The Recipe page's row of up to 8 Recipes the person already has (any written Recipe: Menus past, present and coming, the Cookbook, video imports) that share its main ingredients, protein, dish type or cuisine. HelloFork picks them itself, never asks the Agent for new ones, and hides the row when nothing is similar.
_Avoid_: related recipes, recommendations, you might also like

**Ordered**:
A week whose Order the person says they placed on Instacart. HelloFork can't see Instacart's checkout, so it asks; an Ordered week moves to Past weeks.
_Avoid_: delivered, paid, completed

**Dish picture**:
The drawn card that stands for a dish wherever the reference site shows a photo: its main ingredients' icons on a plate, in the dish's own colours. The core draws it from the recipe's own words, so the same recipe always looks the same.
_Avoid_: photo, image, thumbnail

**Step picture**:
The drawing beside a cooking step (small on the Recipe page and the printable recipe card, big in cook mode): the tool the step uses (pan, pot, oven, cutting board, bowl, whisk, grill) with a mark for what it does (fire, steam, a timer, a knife, a spoon) and up to three of the step's ingredients; the Dish picture for the step that serves the dish; the step's ingredients alone when it names no tool. The core decides it from the step's first cooking verb, title first, with no Agent call, so the same step always gets the same picture.
_Avoid_: step image, step photo, step icon

**Ingredient icon**:
The small picture next to an ingredient's name, from the bundled Noto Emoji set (tofu and tempeh, which Noto lacks, are drawn for HelloFork in its style); a generic jar for a food HelloFork doesn't know.
_Avoid_: thumbnail, emoji

**Recipe text**:
The clean plain-text version of a Recipe (title, servings, ingredients at those servings, numbered steps) that "Copy recipe" puts on the clipboard and "Share…" hands to the computer's share sheet. The core writes it, so Copy and Share always carry the same words.
_Avoid_: export, plain recipe

**Recipe card**:
The printable two-page version of a Recipe, from "Print recipe card" on the Recipe page, the Box and the Cookbook: page 1 has the Dish picture, ingredients at the servings, allergens and nutrition; page 2 the numbered steps with their titles. It prints through the system print dialog, which also saves it as a PDF.
_Avoid_: printout, PDF, recipe sheet

**Goal**:
What the person wants from their dinners overall (save money, save time, eat healthier…), up to 3, picked in the Plan. Goals steer the Agent's Menu; they never filter or badge a card.
_Avoid_: objective, aim, preference (a Preference is a kind of food)

**Nutrition goal**:
A per-serving target the person picks in the Plan (High protein, Calorie smart, Lower carb, High fiber, Lower sodium), up to 3. The core checks each written Recipe's own nutrition against the targets and the card wears a badge for each of the Plan's goals it meets, on every screen that shows the card (Menu, Past weeks, Cookbook, Similar recipes).
_Avoid_: diet (a Diet is how they eat), macro target, nutrition tag

**Salt to taste**:
A salt line with no amount. HelloFork's Nutrition counts it as ¼ teaspoon of table salt per serving (ticket #125) and the Recipe page says the salt was assumed.
_Avoid_: unmeasured salt, seasoning
