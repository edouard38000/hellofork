//! Local storage: everything the person does is kept on their computer in one SQLite file
//! (`<data dir>/hellofork.db`). Lifted from the earlier recipe-video project's SQLite repo (`app/src/repo.rs`, sqlx with
//! migrations under `migrations/`): contract types are stored as their JSON, ids and weeks are columns.
//!
//! [`Store`] is the storage API every service uses: the core API methods in `api/` read and write through
//! it, and feature tickets (Menu writing, swaps, Box, Order, Video import) call its typed methods.
//! Cheap to clone (a pool handle).

use std::path::Path;
use std::str::FromStr;
use std::time::Duration;

use chrono::{NaiveDate, SecondsFormat, Utc};
use serde::Serialize;
use serde::de::DeserializeOwned;
use sqlx::sqlite::{
    SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions, SqliteRow,
    SqliteSynchronous,
};
use sqlx::{Row, Sqlite, Transaction};

use crate::error::{CoreError, ErrorCode, Result};
use crate::types::*;
use crate::weeks;

static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

/// The database file's name inside the data folder.
pub const DB_FILE: &str = "hellofork.db";

/// Recipes per week before a Plan is saved.
pub const DEFAULT_PICK_LIMIT: u8 = 3;

/// The Pantry staples Settings start with (ingredient names left out of the Order by default). The one list:
/// Settings carry it as `defaultStaples`, which the Settings screen's "Reset to defaults" saves.
pub const DEFAULT_STAPLES: &[&str] = &[
    "salt",
    "black pepper",
    "olive oil",
    "vegetable oil",
    "sugar",
    "all-purpose flour",
];

fn db(e: impl std::fmt::Display) -> CoreError {
    CoreError::internal(format!("sqlite: {e}"))
}

fn not_found(what: impl std::fmt::Display) -> CoreError {
    CoreError::new(ErrorCode::NotFound, format!("{what} not found"))
}

fn invalid(message: impl Into<String>) -> CoreError {
    CoreError::new(ErrorCode::Invalid, message)
}

fn to_json<T: Serialize>(value: &T) -> Result<String> {
    Ok(serde_json::to_string(value)?)
}

fn from_json<T: DeserializeOwned>(text: &str) -> Result<T> {
    Ok(serde_json::from_str(text)?)
}

fn body<T: DeserializeOwned>(row: &SqliteRow) -> Result<T> {
    from_json(row.get::<&str, _>("body"))
}

/// A stored Recipe with its allergens decided now by [`crate::allergens::derive`] (ticket #93), its nutrition
/// worked out now by [`crate::nutrition::derive`] (ticket #105) and its pictures drawn now by
/// [`crate::pictures::dress_recipe`] (ticket #104), so Recipes saved before those tickets, or before a table
/// change, load with the core's answers.
fn recipe_body(row: &SqliteRow) -> Result<Recipe> {
    let mut recipe: Recipe = body(row)?;
    crate::allergens::derive(&mut recipe.draft);
    crate::nutrition::derive(&mut recipe.draft);
    crate::pictures::dress_recipe(&mut recipe);
    Ok(recipe)
}

/// A stored card with its `cooked` mark from its column and its picture drawn now: its written Recipe's picture
/// when the row carries one (`recipe_body`, so the two always match), else from the card's own words
/// ([`crate::pictures::dress_card`]). Its badges are the Plan's nutrition goals (`nutrition_goals`) that written
/// Recipe meets, from its nutrition worked out now ([`crate::goals::badges`]); none before the Recipe is written.
/// Ticket #142: this is the one place badges are kept to the Plan, so every screen that shows a stored card (the
/// Menu, Past weeks, the Cookbook, Similar recipes) gets the same ones.
fn card_row(row: &SqliteRow, nutrition_goals: &[NutritionGoal]) -> Result<RecipeCard> {
    let mut card: RecipeCard = body(row)?;
    card.cooked = row.get::<i64, _>("cooked") != 0;
    // A Recipe body that doesn't read fails its own page, never the Menu: the card then draws from its words.
    match row
        .get::<Option<&str>, _>("recipe_body")
        .and_then(|text| from_json::<Recipe>(text).ok())
    {
        Some(mut recipe) => {
            card.picture = crate::pictures::recipe_picture(&recipe.draft);
            crate::nutrition::derive(&mut recipe.draft);
            card.badges = crate::goals::plan_badges(&recipe.draft.nutrition, nutrition_goals);
            card.price_estimate = crate::prices::recipe_estimate(&recipe.draft);
        }
        None => {
            crate::pictures::dress_card(&mut card);
            card.badges = Vec::new();
            card.price_estimate = None;
        }
    }
    Ok(card)
}

/// [`DEFAULT_STAPLES`] as Settings carry them.
fn default_staples() -> Vec<String> {
    DEFAULT_STAPLES.iter().map(|s| s.to_string()).collect()
}

/// The Settings a row stores, with `defaultStaples` from [`DEFAULT_STAPLES`] (never stored, so it can't go stale).
fn settings_body(row: &SqliteRow) -> Result<Settings> {
    let mut stored: serde_json::Value = body(row)?;
    if let Some(fields) = stored.as_object_mut() {
        fields.insert("defaultStaples".into(), serde_json::json!(DEFAULT_STAPLES));
    }
    Ok(serde_json::from_value(stored)?)
}

/// Settings as stored: without `defaultStaples` (the core's list).
fn settings_json(settings: &Settings) -> Result<String> {
    let mut stored = serde_json::to_value(settings)?;
    if let Some(fields) = stored.as_object_mut() {
        fields.remove("defaultStaples");
    }
    to_json(&stored)
}

/// A snake_case enum's JSON string ("writing").
fn enum_str<T: Serialize>(value: &T) -> Result<String> {
    match serde_json::to_value(value)? {
        serde_json::Value::String(s) => Ok(s),
        other => Err(CoreError::internal(format!("not a unit enum: {other}"))),
    }
}

fn enum_from<T: DeserializeOwned>(s: &str) -> Result<T> {
    Ok(serde_json::from_value(serde_json::Value::String(
        s.to_string(),
    ))?)
}

/// Now, as the contract's RFC 3339 timestamp.
pub fn now() -> Timestamp {
    Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// The Settings before onboarding.
pub fn default_settings() -> Settings {
    Settings {
        agent: None,
        reach: None,
        store: None,
        postal_code: None,
        cookie_browser: None,
        staples: default_staples(),
        default_staples: default_staples(),
        onboarded: false,
    }
}

/// Checks a Plan against the Plan picker's rules.
pub fn validate_plan(plan: &Plan) -> Result<()> {
    if plan.preferences.is_empty() || plan.preferences.len() > 6 {
        return Err(invalid("pick 1 to 6 preferences"));
    }
    let unique: std::collections::HashSet<_> = plan.preferences.iter().collect();
    if unique.len() != plan.preferences.len() {
        return Err(invalid("a preference is picked twice"));
    }
    if ![2, 3, 4, 6].contains(&plan.people) {
        return Err(invalid("people must be 2, 3, 4 or 6"));
    }
    if !(2..=6).contains(&plan.recipes_per_week) {
        return Err(invalid("recipes per week must be 2 to 6"));
    }
    plan.check_tastes().map_err(invalid)?;
    check_up_to_three(&plan.goals, "goals")?;
    check_up_to_three(&plan.nutrition_goals, "nutrition goals")?;
    Ok(())
}

/// The goals steps' rule (ticket #106): at most 3, none twice.
fn check_up_to_three<T: Eq + std::hash::Hash>(items: &[T], what: &str) -> Result<()> {
    if items.len() > 3 {
        return Err(invalid(format!("pick up to 3 {what}")));
    }
    let unique: std::collections::HashSet<_> = items.iter().collect();
    if unique.len() != items.len() {
        return Err(invalid(format!("one of the {what} is picked twice")));
    }
    Ok(())
}

/// SQLite persistence for HelloFork.
#[derive(Debug, Clone)]
pub struct Store {
    pool: SqlitePool,
}

/// How long a write waits for the database's write lock (ticket #127).
const BUSY_TIMEOUT: Duration = Duration::from_secs(30);

/// How long a call waits for one of the pool's connections. Well past [`BUSY_TIMEOUT`]: every connection may be
/// waiting that long for the write lock, and opening one waits for the disk. sqlx's 30 s default ran out on a
/// loaded machine ("pool timed out while waiting for an open connection").
const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(2 * 60);

impl Store {
    /// Opens (creating it and the folder if missing) `<data_dir>/hellofork.db` and runs the migrations.
    pub async fn open(data_dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(data_dir)
            .map_err(|e| CoreError::internal(format!("{}: {e}", data_dir.display())))?;
        Self::open_file(&data_dir.join(DB_FILE)).await
    }

    /// Opens (creating if missing) the database file at `path` and runs the migrations.
    pub async fn open_file(path: &Path) -> Result<Self> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            // ADR-010: with WAL, NORMAL stops each commit from waiting on fsync, so the write lock is held briefly.
            .synchronous(SqliteSynchronous::Normal)
            // Ticket #127: a write waits this long for another connection's write (a background Recipe, the
            // phone's request) before "database is locked". sqlx's 5 s default ran out on a loaded machine.
            .busy_timeout(BUSY_TIMEOUT)
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(4)
            .acquire_timeout(ACQUIRE_TIMEOUT)
            .connect_with(options)
            .await
            .map_err(db)?;
        Self::migrate(pool).await
    }

    /// A fresh in-memory database (unit tests). One connection that never expires, so the data lives as
    /// long as the store.
    pub async fn in_memory() -> Result<Self> {
        let options = SqliteConnectOptions::from_str("sqlite::memory:")
            .map_err(db)?
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .min_connections(1)
            .idle_timeout(None)
            .max_lifetime(None)
            .connect_with(options)
            .await
            .map_err(db)?;
        Self::migrate(pool).await
    }

    async fn migrate(pool: SqlitePool) -> Result<Self> {
        MIGRATOR.run(&pool).await.map_err(db)?;
        Ok(Self { pool })
    }

    /// The pool, for the few tables another module keeps (`agent_runs`, [`crate::jobs`]).
    pub(crate) fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    /// Closes the pool (waits for open connections). Dropping the store also closes it, eventually.
    pub async fn close(&self) {
        self.pool.close().await;
    }

    // ---------------------------------------------------------------- ticket #146

    /// Opens a write transaction with `BEGIN IMMEDIATE`. Every Store transaction that writes starts here.
    /// It takes the write lock at its start, waiting up to [`BUSY_TIMEOUT`] for another writer. sqlx's plain
    /// `begin()` is `BEGIN DEFERRED`: a transaction that read before it wrote would have to upgrade its lock
    /// later, and SQLite fails that upgrade at once with "database is locked" when another connection holds
    /// the write lock, without waiting (waiting can't help: once the other commits, its read is stale).
    async fn write_tx(&self) -> Result<Transaction<'static, Sqlite>> {
        self.pool.begin_with("BEGIN IMMEDIATE").await.map_err(db)
    }

    // ---------------------------------------------------------------- end ticket #146

    // ---------------------------------------------------------------- Plan

    /// The saved Plan, or `None` before the Plan picker.
    pub async fn plan(&self) -> Result<Option<Plan>> {
        plan_in(&self.pool).await
    }

    /// The saved Plan's nutrition goals, in its order; none before the Plan picker (ticket #142: the badges a
    /// stored card wears, see `card_row`).
    pub async fn nutrition_goals(&self) -> Result<Vec<NutritionGoal>> {
        Ok(self
            .plan()
            .await?
            .map(|p| p.nutrition_goals)
            .unwrap_or_default())
    }

    /// Saves the Plan (checked with [`validate_plan`]).
    pub async fn save_plan(&self, plan: &Plan) -> Result<()> {
        validate_plan(plan)?;
        sqlx::query("INSERT OR REPLACE INTO plan (id, body) VALUES (1, ?)")
            .bind(to_json(plan)?)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        Ok(())
    }

    /// How many picks a week allows: the Plan's recipes per week (3 before a Plan is saved).
    pub async fn pick_limit(&self) -> Result<u8> {
        pick_limit_in(&self.pool).await
    }

    // ---------------------------------------------------------------- Settings

    /// The saved Settings ([`default_settings`] before onboarding). `defaultStaples` is [`DEFAULT_STAPLES`].
    pub async fn settings(&self) -> Result<Settings> {
        let row = sqlx::query("SELECT body FROM settings WHERE id = 1")
            .fetch_optional(&self.pool)
            .await
            .map_err(db)?;
        let Some(row) = row else {
            return Ok(default_settings());
        };
        settings_body(&row)
    }

    /// Saves Settings as given (except `defaultStaples`, which always follows [`DEFAULT_STAPLES`]).
    pub async fn save_settings(&self, settings: &Settings) -> Result<Settings> {
        sqlx::query(
            "INSERT INTO settings (id, body) VALUES (1, ?)
             ON CONFLICT(id) DO UPDATE SET body = excluded.body",
        )
        .bind(settings_json(settings)?)
        .execute(&self.pool)
        .await
        .map_err(db)?;
        self.settings().await
    }

    /// Changes the fields present in `patch` (a `null` clears the field) and returns the new Settings.
    /// The read and the write share one transaction that takes the write lock first, so two patches sent
    /// together (desktop and phone, or onboarding's quick steps) can't undo each other.
    pub async fn update_settings(&self, patch: SettingsPatch) -> Result<Settings> {
        let mut tx = self.write_tx().await?;
        sqlx::query("INSERT INTO settings (id, body) VALUES (1, ?) ON CONFLICT(id) DO NOTHING")
            .bind(settings_json(&default_settings())?)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        let row = sqlx::query("SELECT body FROM settings WHERE id = 1")
            .fetch_one(&mut *tx)
            .await
            .map_err(db)?;
        let mut s = settings_body(&row)?;
        let SettingsPatch {
            agent,
            reach,
            store,
            postal_code,
            cookie_browser,
            staples,
            onboarded,
        } = patch;
        if let Some(v) = agent {
            s.agent = v;
        }
        if let Some(v) = reach {
            s.reach = v;
        }
        if let Some(v) = store {
            s.store = v;
        }
        if let Some(v) = postal_code {
            s.postal_code = v;
        }
        if let Some(v) = cookie_browser {
            s.cookie_browser = v;
        }
        if let Some(v) = staples {
            s.staples = v;
        }
        if let Some(v) = onboarded {
            s.onboarded = v;
        }
        sqlx::query("UPDATE settings SET body = ? WHERE id = 1")
            .bind(settings_json(&s)?)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        tx.commit().await.map_err(db)?;
        self.settings().await
    }

    // ---------------------------------------------------------------- Recipes

    /// Saves a full Recipe (insert or replace). Every card with its id, in any week, becomes `ready` and takes
    /// the Recipe's calories (`recipes::card_calories`), so the card and the recipe page show one number.
    pub async fn save_recipe(&self, recipe: &Recipe) -> Result<()> {
        // Every stored Recipe carries the core's nutrition (and the Agent's own figures beside it), whichever
        // path wrote it, so its Menu card's calories below are HelloFork's where the table knows the ingredients.
        let mut recipe = recipe.clone();
        crate::nutrition::derive(&mut recipe.draft);
        let recipe = &recipe;
        let mut tx = self.write_tx().await?;
        sqlx::query(
            "INSERT INTO recipes (id, created_at, body) VALUES (?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET body = excluded.body",
        )
        .bind(&recipe.id)
        .bind(&recipe.created_at)
        .bind(to_json(recipe)?)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        let calories = crate::recipes::card_calories(&recipe.draft.nutrition).map(i64::from);
        sqlx::query(
            "UPDATE menu_cards
             SET body = json_set(body, '$.recipeStatus', 'ready',
                                 '$.calories', COALESCE(?, json_extract(body, '$.calories')))
             WHERE recipe_id = ?",
        )
        .bind(calories)
        .bind(&recipe.id)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        tx.commit().await.map_err(db)?;
        Ok(())
    }

    /// A full Recipe, or `None` when it isn't written yet.
    pub async fn recipe(&self, id: &str) -> Result<Option<Recipe>> {
        let row = sqlx::query("SELECT body FROM recipes WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db)?;
        row.as_ref().map(recipe_body).transpose()
    }

    /// Every saved Recipe, newest first.
    pub async fn recipes(&self) -> Result<Vec<Recipe>> {
        let rows = sqlx::query("SELECT body FROM recipes ORDER BY created_at DESC, rowid DESC")
            .fetch_all(&self.pool)
            .await
            .map_err(db)?;
        rows.iter().map(recipe_body).collect()
    }

    // ---------------------------------------------------------------- Menus and cards

    /// A week's Menu (status `empty`, no cards, when none was written yet).
    pub async fn menu(&self, week: &str) -> Result<Menu> {
        let week = weeks::parse(week)?;
        let pick_limit = self.pick_limit().await?;
        let row = sqlx::query("SELECT status, job_id FROM menus WHERE week = ?")
            .bind(&week)
            .fetch_optional(&self.pool)
            .await
            .map_err(db)?;
        let (status, job_id) = match row {
            Some(r) => (
                enum_from(r.get::<&str, _>("status"))?,
                r.get::<Option<String>, _>("job_id"),
            ),
            None => (MenuStatus::Empty, None),
        };
        Ok(Menu {
            cards: self.cards(&week).await?,
            picks: self.picks(&week).await?,
            week,
            status,
            pick_limit,
            job_id,
            // Filled by the Menu service (`crate::menu::annotate`) when it reads the Menu.
            error: None,
            suggested_picks: Vec::new(),
            note: None,
        })
    }

    /// A week's cards, in display order, with their cooked marks.
    pub async fn cards(&self, week: &str) -> Result<Vec<RecipeCard>> {
        let rows = sqlx::query(
            "SELECT c.body, c.cooked, r.body AS recipe_body FROM menu_cards c \
             LEFT JOIN recipes r ON r.id = c.recipe_id WHERE c.week = ? ORDER BY c.position, c.rowid",
        )
        .bind(week)
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        let goals = self.nutrition_goals().await?;
        rows.iter().map(|row| card_row(row, &goals)).collect()
    }

    /// One card of a week's Menu.
    pub async fn card(&self, week: &str, recipe_id: &str) -> Result<Option<RecipeCard>> {
        let row = sqlx::query(
            "SELECT c.body, c.cooked, r.body AS recipe_body FROM menu_cards c \
                LEFT JOIN recipes r ON r.id = c.recipe_id WHERE c.week = ? AND c.recipe_id = ?",
        )
        .bind(week)
        .bind(recipe_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        let goals = self.nutrition_goals().await?;
        row.as_ref().map(|row| card_row(row, &goals)).transpose()
    }

    /// The newest week's card with this Recipe id, with its week (ticket #9: the Recipe writer reads the card).
    pub async fn find_card(&self, recipe_id: &str) -> Result<Option<(WeekId, RecipeCard)>> {
        let row = sqlx::query(
            "SELECT week FROM menu_cards WHERE recipe_id = ? ORDER BY week DESC LIMIT 1",
        )
        .bind(recipe_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        let Some(row) = row else { return Ok(None) };
        let week: String = row.get("week");
        Ok(self.card(&week, recipe_id).await?.map(|c| (week, c)))
    }

    /// A week's picks, in the order picked.
    pub async fn picks(&self, week: &str) -> Result<Vec<RecipeId>> {
        let rows = sqlx::query("SELECT recipe_id FROM picks WHERE week = ? ORDER BY position")
            .bind(week)
            .fetch_all(&self.pool)
            .await
            .map_err(db)?;
        Ok(rows.iter().map(|r| r.get("recipe_id")).collect())
    }

    /// Sets a week's Menu status and job (creating the Menu row if needed); cards and picks stay.
    pub async fn set_menu_status(
        &self,
        week: &str,
        status: MenuStatus,
        job_id: Option<&str>,
    ) -> Result<()> {
        let week = weeks::parse(week)?;
        sqlx::query(
            "INSERT INTO menus (week, status, job_id, updated_at) VALUES (?, ?, ?, ?)
             ON CONFLICT(week) DO UPDATE SET status = excluded.status, job_id = excluded.job_id,
                                             updated_at = excluded.updated_at",
        )
        .bind(&week)
        .bind(enum_str(&status)?)
        .bind(job_id)
        .bind(now())
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    /// Starts (or restarts) writing a week's Menu, status `writing`: clears the Agent's cards and their
    /// picks. Cards the person brought there ([`CardSource::Person`]) stay, in their places, with their picks.
    pub async fn start_menu(&self, week: &str, job_id: Option<&str>) -> Result<()> {
        let week = weeks::parse(week)?;
        let mut tx = self.write_tx().await?;
        for sql in [
            "DELETE FROM menu_cards WHERE week = ?1 AND source = 'agent'",
            "DELETE FROM picks WHERE week = ?1
               AND recipe_id NOT IN (SELECT recipe_id FROM menu_cards WHERE week = ?1)",
        ] {
            sqlx::query(sql)
                .bind(&week)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
        }
        // An upsert, not `INSERT OR REPLACE`: replacing the Menu row would cascade-delete its kept cards.
        sqlx::query(
            "INSERT INTO menus (week, status, job_id, updated_at) VALUES (?, ?, ?, ?)
             ON CONFLICT(week) DO UPDATE SET status = excluded.status, job_id = excluded.job_id,
                                             updated_at = excluded.updated_at",
        )
        .bind(&week)
        .bind(enum_str(&MenuStatus::Writing)?)
        .bind(job_id)
        .bind(now())
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        tx.commit().await.map_err(db)?;
        Ok(())
    }

    /// Adds a card at the end of a week's Menu (creating the Menu as `writing` if needed), from
    /// [`CardSource::of`] its origin. A card with the same id already on that Menu is replaced in place,
    /// keeping its cooked mark.
    pub async fn add_card(&self, week: &str, card: &RecipeCard) -> Result<()> {
        self.add_card_from(week, card, CardSource::of(card)).await
    }

    /// [`Store::add_card`], saying who put the card there. A card already on that Menu keeps `person` once it
    /// has it.
    pub async fn add_card_from(
        &self,
        week: &str,
        card: &RecipeCard,
        source: CardSource,
    ) -> Result<()> {
        let week = weeks::parse(week)?;
        let mut tx = self.write_tx().await?;
        sqlx::query(
            "INSERT OR IGNORE INTO menus (week, status, job_id, updated_at)
             VALUES (?, 'writing', NULL, ?)",
        )
        .bind(&week)
        .bind(now())
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        sqlx::query(
            "INSERT INTO menu_cards (week, recipe_id, position, cooked, body, source)
             VALUES (?, ?, (SELECT COALESCE(MAX(position), -1) + 1 FROM menu_cards WHERE week = ?), ?, ?, ?)
             ON CONFLICT(week, recipe_id) DO UPDATE SET body = excluded.body,
                 source = CASE WHEN excluded.source = 'person' THEN 'person' ELSE menu_cards.source END",
        )
        .bind(&week)
        .bind(&card.id)
        .bind(&week)
        .bind(card.cooked)
        .bind(to_json(&card_body(card))?)
        .bind(source.as_str())
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        tx.commit().await.map_err(db)?;
        Ok(())
    }

    /// Replaces a card already on a week's Menu (same id), keeping its place and cooked mark.
    pub async fn update_card(&self, week: &str, card: &RecipeCard) -> Result<()> {
        let done = sqlx::query("UPDATE menu_cards SET body = ? WHERE week = ? AND recipe_id = ?")
            .bind(to_json(&card_body(card))?)
            .bind(week)
            .bind(&card.id)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(not_found(format!("card {} in {week}", card.id)));
        }
        Ok(())
    }

    /// Swaps one card for another in the same place. The old card's pick (if any) goes to the new card.
    /// The new card must not repeat that week's Menu: no other card of the week may have its id, nor its
    /// dish (its title, as [`crate::menu::norm`] reads it). The new card is the Agent's ([`CardSource::Agent`]),
    /// whoever put the old one there.
    pub async fn replace_card(&self, week: &str, old_id: &str, card: &RecipeCard) -> Result<()> {
        self.replace_card_from(week, old_id, std::slice::from_ref(card))
            .await
            .map(|_| ())
    }

    /// [`Store::replace_card`] with the first of `cards` that doesn't repeat the week's Menu, which it returns.
    /// When every one repeats it, nothing changes and the error (Invalid) names the first card's repeat.
    pub async fn replace_card_from(
        &self,
        week: &str,
        old_id: &str,
        cards: &[RecipeCard],
    ) -> Result<RecipeCard> {
        // Tickets #159 and #163: the repeat checks (id and dish) run inside the transaction, which holds the
        // write lock from its start ([`Store::write_tx`]), so no other write (a background Recipe, the phone)
        // can add the same card or dish between the check and the swap. Any error rolls it back.
        let mut tx = self.write_tx().await?;
        let others: Vec<(String, Option<String>)> = sqlx::query_as(
            "SELECT recipe_id, json_extract(body, '$.title') FROM menu_cards
             WHERE week = ? AND recipe_id != ?",
        )
        .bind(week)
        .bind(old_id)
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
        let repeat = |card: &RecipeCard| {
            let dish = crate::menu::norm(&card.title);
            others.iter().find_map(|(id, title)| {
                if *id == card.id {
                    Some(format!("{} is already on {week}'s Menu", card.id))
                } else if title
                    .as_deref()
                    .is_some_and(|t| crate::menu::norm(t) == dish)
                {
                    Some(format!("{} is already on {week}'s Menu", card.title))
                } else {
                    None
                }
            })
        };
        let Some(card) = cards.iter().find(|c| repeat(c).is_none()) else {
            let why = cards
                .first()
                .and_then(repeat)
                .unwrap_or_else(|| "no card to swap in".into());
            return Err(invalid(why));
        };
        // Test seam: must stay directly after the repeat checks, inside the transaction.
        #[cfg(test)]
        swap_race_tests::between_check_and_write().await;
        let done = sqlx::query(
            "UPDATE menu_cards SET recipe_id = ?, cooked = 0, body = ?, source = 'agent'
             WHERE week = ? AND recipe_id = ?",
        )
        .bind(&card.id)
        .bind(to_json(&card_body(card))?)
        .bind(week)
        .bind(old_id)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(not_found(format!("card {old_id} in {week}")));
        }
        sqlx::query("UPDATE picks SET recipe_id = ? WHERE week = ? AND recipe_id = ?")
            .bind(&card.id)
            .bind(week)
            .bind(old_id)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        tx.commit().await.map_err(db)?;
        Ok(card.clone())
    }

    /// Sets the full-Recipe status on every card with this id, in every week.
    pub async fn set_recipe_status(&self, recipe_id: &str, status: RecipeStatus) -> Result<()> {
        sqlx::query(
            "UPDATE menu_cards SET body = json_set(body, '$.recipeStatus', ?) WHERE recipe_id = ?",
        )
        .bind(enum_str(&status)?)
        .bind(recipe_id)
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    /// Sets a week's picks. Each pick must be a card on that week's Menu, at most the Plan's recipes per
    /// week, no repeats; Past weeks can't change.
    pub async fn set_picks(
        &self,
        week: &str,
        picks: &[RecipeId],
        today: NaiveDate,
    ) -> Result<Menu> {
        let week = weeks::parse(week)?;
        if weeks::kind(&week, today)? == WeekKind::Past {
            return Err(invalid("a past week's picks can't change"));
        }
        // The transaction holds the write lock from its start ([`Store::write_tx`]), so checking against the
        // Plan (ticket #162) and the cards inside it means a Plan change, a Menu rewrite or a swap can't slip in
        // between. Any error rolls it back.
        let mut tx = self.write_tx().await?;
        let limit = pick_limit_in(&mut *tx).await?;
        if picks.len() > limit as usize {
            return Err(invalid(format!(
                "your Plan allows {limit} recipes per week"
            )));
        }
        // Test seam: must stay directly after the recipes-per-week check, inside the transaction.
        #[cfg(test)]
        picks_race_tests::between_recipes_per_week_check_and_write().await;
        sqlx::query("DELETE FROM picks WHERE week = ?")
            .bind(&week)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        let cards: Vec<String> =
            sqlx::query_scalar("SELECT recipe_id FROM menu_cards WHERE week = ?")
                .bind(&week)
                .fetch_all(&mut *tx)
                .await
                .map_err(db)?;
        for (i, pick) in picks.iter().enumerate() {
            if picks[..i].contains(pick) {
                return Err(invalid(format!("{pick} is picked twice")));
            }
            if !cards.contains(pick) {
                return Err(not_found(format!("card {pick} in {week}")));
            }
        }
        for (i, pick) in picks.iter().enumerate() {
            sqlx::query("INSERT INTO picks (week, recipe_id, position) VALUES (?, ?, ?)")
                .bind(&week)
                .bind(pick)
                .bind(i as i64)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
        }
        tx.commit().await.map_err(db)?;
        self.menu(&week).await
    }

    /// Marks a card cooked (or not) in its week and returns the updated card.
    pub async fn set_cooked(
        &self,
        week: &str,
        recipe_id: &str,
        cooked: bool,
    ) -> Result<RecipeCard> {
        let week = weeks::parse(week)?;
        let done = sqlx::query("UPDATE menu_cards SET cooked = ? WHERE week = ? AND recipe_id = ?")
            .bind(cooked)
            .bind(&week)
            .bind(recipe_id)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(not_found(format!("card {recipe_id} in {week}")));
        }
        self.card(&week, recipe_id)
            .await?
            .ok_or_else(|| not_found(format!("card {recipe_id} in {week}")))
    }

    // ---------------------------------------------------------------- Weeks

    /// One week's tab or Past weeks summary, seen from `today`.
    pub async fn week_summary(&self, week: &str, today: NaiveDate) -> Result<WeekSummary> {
        let week = weeks::parse(week)?;
        let (start_date, end_date, label) = weeks::dates(&week)?;
        let row = sqlx::query(
            "SELECT
               (SELECT status FROM menus WHERE week = ?1) AS status,
               (SELECT COUNT(*) FROM picks WHERE week = ?1) AS picks,
               (SELECT COUNT(*) FROM menu_cards WHERE week = ?1 AND cooked = 1) AS cooked,
               (SELECT marked_at FROM ordered_weeks WHERE week = ?1) AS ordered_at",
        )
        .bind(&week)
        .fetch_one(&self.pool)
        .await
        .map_err(db)?;
        let menu_status = match row.get::<Option<&str>, _>("status") {
            Some(s) => enum_from(s)?,
            None => MenuStatus::Empty,
        };
        Ok(WeekSummary {
            kind: weeks::kind(&week, today)?,
            start_date,
            end_date,
            label,
            menu_status,
            picks: row.get::<i64, _>("picks") as u32,
            cooked: row.get::<i64, _>("cooked") as u32,
            ordered: row.get::<Option<String>, _>("ordered_at").is_some(),
            ordered_at: row.get("ordered_at"),
            id: week,
        })
    }

    /// The Menu tabs: this week and the next two.
    pub async fn list_weeks(&self, today: NaiveDate) -> Result<Vec<WeekSummary>> {
        let mut out = Vec::with_capacity(weeks::TAB_WEEKS);
        for week in weeks::tab_weeks(today) {
            out.push(self.week_summary(&week, today).await?);
        }
        Ok(out)
    }

    /// Every week before this one that has a Menu or an Order, plus every Ordered week (an Ordered week
    /// moves to Past weeks, even this week or a coming one), newest first, with its picked cards (and their
    /// cooked marks) and its latest Order.
    pub async fn past_weeks(&self, today: NaiveDate) -> Result<Vec<PastWeek>> {
        let this_week = weeks::week_id(today);
        let rows = sqlx::query(
            "SELECT week, EXISTS (SELECT 1 FROM ordered_weeks o WHERE o.week = w.week) AS ordered
             FROM (SELECT week FROM menus UNION SELECT week FROM orders UNION SELECT week FROM ordered_weeks) w
             ORDER BY week DESC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        let mut out = Vec::new();
        for row in rows {
            let week: String = row.get("week");
            // Ids sort as dates ("2026-W09" < "2026-W49" < "2027-W01").
            if week >= this_week && !row.get::<bool, _>("ordered") {
                continue;
            }
            let cards = self.cards(&week).await?;
            let picks = self
                .picks(&week)
                .await?
                .into_iter()
                .filter_map(|id| cards.iter().find(|c| c.id == id).cloned())
                .collect();
            out.push(PastWeek {
                week: self.week_summary(&week, today).await?,
                picks,
                order: self.latest_order(&week).await?,
            });
        }
        Ok(out)
    }

    /// Marks `week` Ordered (the person said they placed its Order on Instacart) or takes the mark back, and
    /// returns the week's summary. Marking a week already Ordered keeps when it was first marked.
    pub async fn set_ordered(
        &self,
        week: &str,
        ordered: bool,
        today: NaiveDate,
    ) -> Result<WeekSummary> {
        let week = weeks::parse(week)?;
        let query = if ordered {
            sqlx::query("INSERT OR IGNORE INTO ordered_weeks (week, marked_at) VALUES (?, ?)")
                .bind(&week)
                .bind(now())
        } else {
            sqlx::query("DELETE FROM ordered_weeks WHERE week = ?").bind(&week)
        };
        query.execute(&self.pool).await.map_err(db)?;
        self.week_summary(&week, today).await
    }

    // ---------------------------------------------------------------- Box

    /// Saves a week's Box (Pantry moves and checklist ticks included).
    pub async fn save_box(&self, week_box: &WeekBox) -> Result<()> {
        let week = weeks::parse(&week_box.week)?;
        sqlx::query("INSERT OR REPLACE INTO boxes (week, body) VALUES (?, ?)")
            .bind(&week)
            .bind(to_json(week_box)?)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        Ok(())
    }

    /// A week's saved Box, if one was built, each line with its icon drawn now ([`crate::pictures::icon`]).
    pub async fn week_box(&self, week: &str) -> Result<Option<WeekBox>> {
        let row = sqlx::query("SELECT body FROM boxes WHERE week = ?")
            .bind(week)
            .fetch_optional(&self.pool)
            .await
            .map_err(db)?;
        let mut week_box: Option<WeekBox> = row.as_ref().map(body).transpose()?;
        for line in week_box.iter_mut().flat_map(|b| b.lines.iter_mut()) {
            line.icon = crate::pictures::icon(&line.name).to_string();
        }
        Ok(week_box)
    }

    // ---------------------------------------------------------------- Orders

    /// Saves what an Order did (insert or replace by id).
    pub async fn save_order(&self, order: &OrderResult) -> Result<()> {
        let week = weeks::parse(&order.week)?;
        sqlx::query(
            "INSERT OR REPLACE INTO orders (id, week, finished_at, body) VALUES (?, ?, ?, ?)",
        )
        .bind(&order.id)
        .bind(&week)
        .bind(&order.finished_at)
        .bind(to_json(order)?)
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    pub async fn order(&self, id: &str) -> Result<Option<OrderResult>> {
        let row = sqlx::query("SELECT body FROM orders WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db)?;
        row.as_ref().map(body).transpose()
    }

    /// A week's most recent Order.
    pub async fn latest_order(&self, week: &str) -> Result<Option<OrderResult>> {
        let row = sqlx::query(
            "SELECT body FROM orders WHERE week = ? ORDER BY finished_at DESC, rowid DESC LIMIT 1",
        )
        .bind(week)
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        row.as_ref().map(body).transpose()
    }

    // ---------------------------------------------------------------- Jobs

    /// Saves a job (insert or update by id). Keep `createdAt` as first saved: the sort column keeps the
    /// first value. Timestamps sort as text, so write them with [`now`] (whole seconds, `Z`).
    pub async fn save_job(&self, job: &Job) -> Result<()> {
        sqlx::query(
            "INSERT INTO jobs (id, kind, status, week, created_at, updated_at, body)
             VALUES (?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET status = excluded.status, week = excluded.week,
                 updated_at = excluded.updated_at, body = excluded.body",
        )
        .bind(&job.id)
        .bind(enum_str(&job.kind)?)
        .bind(enum_str(&job.status)?)
        .bind(&job.week)
        .bind(&job.created_at)
        .bind(&job.updated_at)
        .bind(to_json(job)?)
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    pub async fn job(&self, id: &str) -> Result<Option<Job>> {
        let row = sqlx::query("SELECT body FROM jobs WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db)?;
        row.as_ref().map(body).transpose()
    }

    /// Jobs not in a final status (done, no_recipe, failed, cancelled), oldest first: what to resume or
    /// mark failed after a restart.
    pub async fn unfinished_jobs(&self) -> Result<Vec<Job>> {
        let rows = sqlx::query(
            "SELECT body FROM jobs
             WHERE status NOT IN ('done', 'no_recipe', 'failed', 'cancelled')
             ORDER BY created_at, rowid",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        rows.iter().map(body).collect()
    }

    /// Weeks whose Menu is `writing`, oldest first.
    pub async fn writing_menu_weeks(&self) -> Result<Vec<WeekId>> {
        let rows = sqlx::query("SELECT week FROM menus WHERE status = 'writing' ORDER BY week")
            .fetch_all(&self.pool)
            .await
            .map_err(db)?;
        Ok(rows.iter().map(|r| r.get("week")).collect())
    }

    /// Ids of the cards (any week) whose full Recipe is `writing`.
    pub async fn writing_recipe_ids(&self) -> Result<Vec<RecipeId>> {
        let rows = sqlx::query(
            "SELECT DISTINCT recipe_id FROM menu_cards
             WHERE json_extract(body, '$.recipeStatus') = 'writing' ORDER BY recipe_id",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        Ok(rows.iter().map(|r| r.get("recipe_id")).collect())
    }

    /// The most recent jobs of one kind, newest first (`videoImport.list`).
    pub async fn jobs_of_kind(&self, kind: JobKind, limit: u32) -> Result<Vec<Job>> {
        let rows = sqlx::query(
            "SELECT body FROM jobs WHERE kind = ? ORDER BY created_at DESC, rowid DESC LIMIT ?",
        )
        .bind(enum_str(&kind)?)
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        rows.iter().map(body).collect()
    }

    /// The most recent jobs, newest first.
    pub async fn recent_jobs(&self, limit: u32) -> Result<Vec<Job>> {
        let rows =
            sqlx::query("SELECT body FROM jobs ORDER BY created_at DESC, rowid DESC LIMIT ?")
                .bind(i64::from(limit))
                .fetch_all(&self.pool)
                .await
                .map_err(db)?;
        rows.iter().map(body).collect()
    }

    // ---------------------------------------------------------------- Cookbook and Ratings (ticket #108)

    /// Puts a Recipe in the Cookbook. One already there keeps how and when it first got there. `card` is the
    /// copy of its card kept with the save (ticket #122): a newer copy replaces an older one, `None` keeps it.
    pub async fn save_to_cookbook(
        &self,
        recipe_id: &str,
        source: CookbookSource,
        card: Option<&RecipeCard>,
    ) -> Result<()> {
        let card = card.map(|c| to_json(&card_body(c))).transpose()?;
        sqlx::query(
            "INSERT INTO saved_recipes (recipe_id, source, saved_at, card) VALUES (?, ?, ?, ?)
             ON CONFLICT(recipe_id) DO UPDATE SET card = COALESCE(excluded.card, saved_recipes.card)",
        )
        .bind(recipe_id)
        .bind(enum_str(&source)?)
        .bind(now())
        .bind(card)
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    /// The copy of a Cookbook Recipe's card kept with its save (ticket #122), its picture drawn now; `None` when
    /// the Recipe isn't in the Cookbook or was saved without a card.
    pub async fn saved_card(&self, recipe_id: &str) -> Result<Option<RecipeCard>> {
        let text: Option<Option<String>> =
            sqlx::query_scalar("SELECT card FROM saved_recipes WHERE recipe_id = ?")
                .bind(recipe_id)
                .fetch_optional(&self.pool)
                .await
                .map_err(db)?;
        let Some(text) = text.flatten() else {
            return Ok(None);
        };
        let mut card: RecipeCard = from_json(&text)?;
        crate::pictures::dress_card(&mut card);
        // A copy keeps the badges it had when saved: keep them to today's Plan, as `card_row` does (ticket #142).
        card.badges = crate::goals::for_plan(&card.badges, &self.nutrition_goals().await?);
        Ok(Some(card))
    }

    /// Takes a Recipe out of the Cookbook (saved or imported); its Rating stays.
    pub async fn unsave_from_cookbook(&self, recipe_id: &str) -> Result<()> {
        sqlx::query("DELETE FROM saved_recipes WHERE recipe_id = ?")
            .bind(recipe_id)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        Ok(())
    }

    /// Sets the person's Rating of a Recipe (1 to 5 stars), replacing an earlier one.
    pub async fn rate_recipe(&self, recipe_id: &str, stars: u8) -> Result<()> {
        if !(1..=5).contains(&stars) {
            return Err(invalid("a rating is 1 to 5 stars"));
        }
        sqlx::query(
            "INSERT INTO recipe_ratings (recipe_id, stars, rated_at) VALUES (?, ?, ?)
             ON CONFLICT(recipe_id) DO UPDATE SET stars = excluded.stars, rated_at = excluded.rated_at",
        )
        .bind(recipe_id)
        .bind(i64::from(stars))
        .bind(now())
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    /// A Recipe's place in the Cookbook and its Rating.
    pub async fn cookbook_status(&self, recipe_id: &str) -> Result<CookbookStatus> {
        let row = sqlx::query(
            "SELECT (SELECT source FROM saved_recipes WHERE recipe_id = ?1) AS source,
                    (SELECT saved_at FROM saved_recipes WHERE recipe_id = ?1) AS saved_at,
                    (SELECT stars FROM recipe_ratings WHERE recipe_id = ?1) AS stars",
        )
        .bind(recipe_id)
        .fetch_one(&self.pool)
        .await
        .map_err(db)?;
        Ok(CookbookStatus {
            recipe_id: recipe_id.to_string(),
            source: row
                .get::<Option<&str>, _>("source")
                .map(enum_from)
                .transpose()?,
            saved_at: row.get("saved_at"),
            rating: row.get::<Option<i64>, _>("stars").map(|s| s as u8),
        })
    }

    /// The Cookbook's rows, newest first: each Recipe id with how and when it got there and its Rating.
    pub async fn cookbook_rows(&self) -> Result<Vec<CookbookStatus>> {
        let rows = sqlx::query(
            "SELECT s.recipe_id, s.source, s.saved_at, r.stars FROM saved_recipes s
             LEFT JOIN recipe_ratings r ON r.recipe_id = s.recipe_id
             ORDER BY s.saved_at DESC, s.rowid DESC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        rows.iter()
            .map(|row| {
                Ok(CookbookStatus {
                    recipe_id: row.get("recipe_id"),
                    source: Some(enum_from(row.get::<&str, _>("source"))?),
                    saved_at: row.get("saved_at"),
                    rating: row.get::<Option<i64>, _>("stars").map(|s| s as u8),
                })
            })
            .collect()
    }

    /// Every rated Recipe's title and stars, best first then newest: the written Recipe's title, else its newest
    /// card's. A Rating whose Recipe and cards are all gone is left out.
    pub async fn rated_titles(&self) -> Result<Vec<(String, u8)>> {
        let rows = sqlx::query(
            "SELECT r.stars, COALESCE(
                 (SELECT json_extract(body, '$.title') FROM recipes WHERE id = r.recipe_id),
                 (SELECT json_extract(body, '$.title') FROM menu_cards WHERE recipe_id = r.recipe_id
                  ORDER BY week DESC LIMIT 1)) AS title
             FROM recipe_ratings r ORDER BY r.stars DESC, r.rated_at DESC, r.rowid DESC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        Ok(rows
            .iter()
            .filter_map(|row| {
                let title: Option<String> = row.get("title");
                Some((title?, row.get::<i64, _>("stars") as u8))
            })
            .collect())
    }
}

/// Who put a card on its week's Menu (the `menu_cards.source` column; storage only, not in the contract).
/// Writing a new Menu replaces the Agent's cards and keeps the person's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardSource {
    /// Written by the Agent for that Menu (a Menu write or a swap).
    Agent,
    /// Brought there by the person: Past weeks' "Cook again" or Video import.
    Person,
}

impl CardSource {
    /// From the card's origin: a Video import card is the person's, any other the Agent's. A card brought
    /// back from Past weeks says [`CardSource::Person`] itself ([`Store::add_card_from`]).
    pub fn of(card: &RecipeCard) -> Self {
        match card.origin {
            Origin::VideoImport { .. } => Self::Person,
            Origin::Agent { .. } => Self::Agent,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Agent => "agent",
            Self::Person => "person",
        }
    }
}

/// A card as stored: the week-specific `cooked` mark lives in its own column.
fn card_body(card: &RecipeCard) -> RecipeCard {
    RecipeCard {
        cooked: false,
        ..card.clone()
    }
}

/// The saved Plan, read on `conn`: the pool, or a transaction that must see the Plan it writes under (ticket #162).
async fn plan_in<'e>(conn: impl sqlx::SqliteExecutor<'e>) -> Result<Option<Plan>> {
    let row = sqlx::query("SELECT body FROM plan WHERE id = 1")
        .fetch_optional(conn)
        .await
        .map_err(db)?;
    row.as_ref().map(body).transpose()
}

/// [`Store::pick_limit`], read on `conn` (see [`plan_in`]).
async fn pick_limit_in<'e>(conn: impl sqlx::SqliteExecutor<'e>) -> Result<u8> {
    Ok(plan_in(conn)
        .await?
        .map_or(DEFAULT_PICK_LIMIT, |p| p.recipes_per_week))
}

// -------------------------------------------------------------------- ticket #146

#[cfg(test)]
mod write_tx_tests {
    use std::time::Duration;

    use sqlx::sqlite::SqliteConnectOptions;
    use sqlx::{Connection, SqliteConnection};

    use super::*;

    /// A write transaction that reads before it writes, while another connection wants to write. Opened
    /// `DEFERRED` (sqlx's `begin()`), it holds only a read, so the other connection takes the write lock, and the
    /// transaction's own write then fails at once with "database is locked" (code 5), whatever the busy timeout.
    /// Opened `IMMEDIATE`, it holds the write lock from its start: the other writer is the one that waits.
    /// No timers: the other connection tries once (busy timeout zero), so both outcomes are deterministic.
    #[tokio::test]
    async fn a_write_transaction_that_reads_first_keeps_the_write_lock() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).await.unwrap();
        store.save_settings(&default_settings()).await.unwrap();

        let mut tx = store.write_tx().await.unwrap();
        let read: String = sqlx::query_scalar("SELECT body FROM settings WHERE id = 1")
            .fetch_one(&mut *tx)
            .await
            .unwrap();

        // Another connection (a background Recipe, the phone's request) tries to write meanwhile.
        let options = SqliteConnectOptions::new()
            .filename(dir.path().join(DB_FILE))
            .busy_timeout(Duration::ZERO);
        let mut other = SqliteConnection::connect_with(&options).await.unwrap();
        let other_begin = sqlx::query("BEGIN IMMEDIATE").execute(&mut other).await;

        let own_write = sqlx::query("UPDATE settings SET body = ? WHERE id = 1")
            .bind(&read)
            .execute(&mut *tx)
            .await;
        if other_begin.is_ok() {
            sqlx::query("ROLLBACK").execute(&mut other).await.unwrap();
        }
        own_write.unwrap_or_else(|e| panic!("the write after the read: {e}"));
        tx.commit().await.unwrap();
        let busy = other_begin.expect_err("the other writer can't take the write lock meanwhile");
        assert!(busy.to_string().contains("(code: 5)"), "{busy}");

        // Once the transaction ends, the other connection writes.
        sqlx::query("BEGIN IMMEDIATE")
            .execute(&mut other)
            .await
            .unwrap();
        sqlx::query("INSERT INTO ordered_weeks (week, marked_at) VALUES ('2031-W01', 'x')")
            .execute(&mut other)
            .await
            .unwrap();
        sqlx::query("COMMIT").execute(&mut other).await.unwrap();
    }
}

// -------------------------------------------------------------------- ticket #159

#[cfg(test)]
mod swap_race_tests {
    use std::future::Future;
    use std::path::PathBuf;
    use std::pin::Pin;
    use std::sync::Mutex;
    use std::time::Duration;

    use sqlx::sqlite::SqliteConnectOptions;
    use sqlx::{Connection, SqliteConnection};

    use super::*;

    type Write = Pin<Box<dyn Future<Output = ()> + Send>>;

    tokio::task_local! {
        /// What another writer does while a swap sits between its repeat checks and its write. Only the race
        /// tests below set it, each for its own task, so no other test's swap runs it.
        static BETWEEN: Mutex<Option<Write>>;
    }

    /// Called by [`Store::replace_card_from`] between its repeat checks and its write (test builds only).
    pub(super) async fn between_check_and_write() {
        let write = BETWEEN
            .try_with(|w| w.lock().unwrap().take())
            .ok()
            .flatten();
        if let Some(write) = write {
            write.await;
        }
    }

    fn cards() -> Vec<RecipeCard> {
        let path =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../src/data/fixtures/menu.json");
        let menu: Menu = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        menu.cards
            .into_iter()
            .map(|c| RecipeCard { cooked: false, ..c })
            .collect()
    }

    /// Adds `card` to `week`'s Menu the way [`Store::add_card`] does, from another connection (a background
    /// Recipe, the phone) that tries the write lock once (busy timeout zero), so the outcome is deterministic.
    async fn add_from_another_connection(
        dir: PathBuf,
        week: &'static str,
        card: RecipeCard,
    ) -> sqlx::Result<()> {
        let options = SqliteConnectOptions::new()
            .filename(dir.join(DB_FILE))
            .busy_timeout(Duration::ZERO);
        let mut other = SqliteConnection::connect_with(&options).await?;
        sqlx::query("BEGIN IMMEDIATE").execute(&mut other).await?;
        sqlx::query(
            "INSERT INTO menu_cards (week, recipe_id, position, cooked, body, source)
             VALUES (?, ?, (SELECT COALESCE(MAX(position), -1) + 1 FROM menu_cards WHERE week = ?), 0, ?, 'person')",
        )
        .bind(week)
        .bind(&card.id)
        .bind(week)
        .bind(to_json(&card_body(&card)).unwrap())
        .execute(&mut other)
        .await?;
        sqlx::query("COMMIT").execute(&mut other).await?;
        Ok(())
    }

    /// A swap and an add race to put the same Recipe on a week's Menu. The add tries to land between the swap's
    /// duplicate check and its write: the swap holds the write lock across both, so the add can't, the swap
    /// lands, and the add then finds the card there. The other way round (the add first), the swap is the one
    /// that finds the card there and gets "already on the Menu". Either way the Menu has exactly one such card.
    /// No timers: the add tries the lock once, at a fixed point in the swap.
    #[tokio::test]
    async fn a_swap_and_an_add_racing_for_one_recipe_leave_one_card() {
        const WEEK: &str = "2026-W50";
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).await.unwrap();
        let cards = cards();
        let (first, second, third) = (&cards[0], &cards[1], &cards[2]);
        for card in [first, second] {
            store.add_card(WEEK, card).await.unwrap();
        }
        let count = |id: String| {
            let store = &store;
            async move {
                store
                    .cards(WEEK)
                    .await
                    .unwrap()
                    .iter()
                    .filter(|c| c.id == id)
                    .count()
            }
        };

        // The add tries to land inside the swap of `first` for `third`.
        let (add_tx, add_rx) = tokio::sync::oneshot::channel();
        let (path, card) = (dir.path().to_path_buf(), third.clone());
        let add: Write = Box::pin(async move {
            let _ = add_tx.send(add_from_another_connection(path, WEEK, card).await);
        });
        let swap = BETWEEN
            .scope(
                Mutex::new(Some(add)),
                store.replace_card(WEEK, &first.id, third),
            )
            .await;
        swap.unwrap_or_else(|e| {
            panic!("the swap holds the write lock, so it lands: {}", e.message)
        });
        let add = add_rx
            .await
            .expect("the add should have run between the swap's check and its write");
        let busy = add.expect_err("the add can't write while the swap holds the write lock");
        assert!(busy.to_string().contains("(code: 5)"), "{busy}");
        assert_eq!(count(third.id.clone()).await, 1);
        // Once the swap is done, the add finds the card there and keeps it in place.
        store.add_card(WEEK, third).await.unwrap();
        assert_eq!(count(third.id.clone()).await, 1);

        // The card already there (as when the add lands first): the swap of `second` for `third` loses, with
        // the person's error, and changes nothing.
        let err = store
            .replace_card(WEEK, &second.id, third)
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::Invalid);
        assert_eq!(
            err.message,
            format!("{} is already on {WEEK}'s Menu", third.id)
        );
        assert_eq!(count(third.id.clone()).await, 1);
        assert_eq!(count(second.id.clone()).await, 1);
    }

    /// A card for the same dish as `card` under another id (a background Recipe, the phone, another swap).
    fn twin(card: &RecipeCard) -> RecipeCard {
        RecipeCard {
            id: format!("{}_twin", card.id),
            ..card.clone()
        }
    }

    /// How many cards of `week`'s Menu are `title`'s dish.
    async fn dishes(store: &Store, week: &str, title: &str) -> usize {
        let title = crate::menu::norm(title);
        store
            .cards(week)
            .await
            .unwrap()
            .iter()
            .filter(|c| crate::menu::norm(&c.title) == title)
            .count()
    }

    /// Ticket #163: a swap and an add race to put the same dish (one title, two ids) on a week's Menu. The add
    /// tries to land between the swap's repeat check and its write: the swap holds the write lock across both,
    /// so the add can't and the swap lands with the dish once (this half held since #159). The other way round
    /// (the add first), the swap finds the dish there and changes nothing: this half fails on main, where the
    /// store had no title check. Whatever an add does after the swap is the add's, not this ticket's.
    /// No timers, as above.
    #[tokio::test]
    async fn a_swap_and_an_add_racing_for_one_dish_leave_it_once() {
        const WEEK: &str = "2026-W51";
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).await.unwrap();
        let cards = cards();
        let (first, second, third, fourth) = (&cards[0], &cards[1], &cards[2], &cards[3]);
        for card in [first, second] {
            store.add_card(WEEK, card).await.unwrap();
        }

        // The add of `third`'s dish tries to land inside the swap of `first` for `third`.
        let (add_tx, add_rx) = tokio::sync::oneshot::channel();
        let (path, card) = (dir.path().to_path_buf(), twin(third));
        let add: Write = Box::pin(async move {
            let _ = add_tx.send(add_from_another_connection(path, WEEK, card).await);
        });
        let swap = BETWEEN
            .scope(
                Mutex::new(Some(add)),
                store.replace_card(WEEK, &first.id, third),
            )
            .await;
        swap.unwrap_or_else(|e| {
            panic!("the swap holds the write lock, so it lands: {}", e.message)
        });
        let add = add_rx
            .await
            .expect("the add should have run between the swap's check and its write");
        let busy = add.expect_err("the add can't write while the swap holds the write lock");
        assert!(busy.to_string().contains("(code: 5)"), "{busy}");
        assert_eq!(dishes(&store, WEEK, &third.title).await, 1);

        // The dish already there (as when the add lands first): the swap of `second` for `fourth` finds it and
        // changes nothing.
        store.add_card(WEEK, &twin(fourth)).await.unwrap();
        let before = store.cards(WEEK).await.unwrap();
        let err = store
            .replace_card(WEEK, &second.id, fourth)
            .await
            .expect_err("the swap would put a dish on the Menu twice");
        assert_eq!(err.code, ErrorCode::Invalid);
        assert_eq!(
            err.message,
            format!("{} is already on {WEEK}'s Menu", fourth.title)
        );
        assert_eq!(dishes(&store, WEEK, &fourth.title).await, 1);
        assert_eq!(store.cards(WEEK).await.unwrap(), before);
    }

    /// Ticket #163: a swap whose dish another write landed while the Agent wrote brings the Agent's next card,
    /// and fails with nothing changed when no card is left.
    #[tokio::test]
    async fn a_swap_whose_dish_landed_meanwhile_brings_the_next_card() {
        const WEEK: &str = "2026-W52";
        let store = Store::in_memory().await.unwrap();
        let cards = cards();
        let (first, second, third, fourth) = (&cards[0], &cards[1], &cards[2], &cards[3]);
        for card in [first, second, &twin(third)] {
            store.add_card(WEEK, card).await.unwrap();
        }

        let swapped = store
            .replace_card_from(WEEK, &second.id, &[third.clone(), fourth.clone()])
            .await
            .unwrap();
        assert_eq!(swapped.id, fourth.id);
        let ids: Vec<String> = store
            .cards(WEEK)
            .await
            .unwrap()
            .into_iter()
            .map(|c| c.id)
            .collect();
        assert_eq!(ids, [first.id.clone(), fourth.id.clone(), twin(third).id]);

        let before = store.cards(WEEK).await.unwrap();
        let err = store
            .replace_card_from(WEEK, &first.id, &[third.clone(), fourth.clone()])
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::Invalid);
        assert_eq!(
            err.message,
            format!("{} is already on {WEEK}'s Menu", third.title)
        );
        assert_eq!(store.cards(WEEK).await.unwrap(), before);
    }
}

// -------------------------------------------------------------------- ticket #162

#[cfg(test)]
mod picks_race_tests {
    use std::future::Future;
    use std::path::PathBuf;
    use std::pin::Pin;
    use std::sync::Mutex;
    use std::time::Duration;

    use sqlx::sqlite::SqliteConnectOptions;
    use sqlx::{Connection, SqliteConnection};

    use super::*;

    type Write = Pin<Box<dyn Future<Output = ()> + Send>>;

    tokio::task_local! {
        /// What another writer does while saving the Box sits between its recipes-per-week check and its write.
        /// Only the test below sets it, and only for its own task, so no other test's save runs it.
        static BETWEEN: Mutex<Option<Write>>;
    }

    /// Called by [`Store::set_picks`] between its recipes-per-week check and its write (test builds only).
    pub(super) async fn between_recipes_per_week_check_and_write() {
        let write = BETWEEN
            .try_with(|w| w.lock().unwrap().take())
            .ok()
            .flatten();
        if let Some(write) = write {
            write.await;
        }
    }

    fn cards() -> Vec<RecipeCard> {
        let path =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../src/data/fixtures/menu.json");
        let menu: Menu = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        menu.cards
            .into_iter()
            .map(|c| RecipeCard { cooked: false, ..c })
            .collect()
    }

    fn plan(recipes_per_week: u8) -> Plan {
        Plan {
            preferences: vec![Preference::MeatAndVeggies],
            people: 2,
            recipes_per_week,
            avoid_allergens: vec![],
            avoid_ingredients: vec![],
            notes: String::new(),
            diet: None,
            tastes: Tastes::default(),
            goals: vec![],
            nutrition_goals: vec![],
        }
    }

    /// Saves `plan` the way [`Store::save_plan`] does, from another connection (the phone's Plan page) that
    /// tries the write lock once (busy timeout zero), so the outcome is deterministic.
    async fn save_plan_from_another_connection(dir: PathBuf, plan: Plan) -> sqlx::Result<()> {
        let options = SqliteConnectOptions::new()
            .filename(dir.join(DB_FILE))
            .busy_timeout(Duration::ZERO);
        let mut other = SqliteConnection::connect_with(&options).await?;
        sqlx::query("BEGIN IMMEDIATE").execute(&mut other).await?;
        sqlx::query("INSERT OR REPLACE INTO plan (id, body) VALUES (1, ?)")
            .bind(to_json(&plan).unwrap())
            .execute(&mut other)
            .await?;
        sqlx::query("COMMIT").execute(&mut other).await?;
        Ok(())
    }

    /// Saving the Box with 3 picks races a Plan change down to 2 recipes per week. The Plan change tries to land
    /// between the save's recipes-per-week check and its write: the save holds the write lock across both, so the
    /// Plan change can't, and the 3 picks land under the Plan they were checked against. Once the Plan allows 2,
    /// the same save gets the person's error and changes nothing. No timers: the Plan change tries the lock
    /// once, at a fixed point in the save.
    #[tokio::test]
    async fn a_box_save_never_uses_recipes_per_week_older_than_the_plan() {
        const WEEK: &str = "2026-W50";
        let today = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).await.unwrap();
        store.save_plan(&plan(3)).await.unwrap();
        let cards = cards();
        for card in &cards[..3] {
            store.add_card(WEEK, card).await.unwrap();
        }
        let picks: Vec<RecipeId> = cards[..3].iter().map(|c| c.id.clone()).collect();

        // The Plan change tries to land inside the save of 3 picks.
        let (change_tx, change_rx) = tokio::sync::oneshot::channel();
        let path = dir.path().to_path_buf();
        let change: Write = Box::pin(async move {
            let _ = change_tx.send(save_plan_from_another_connection(path, plan(2)).await);
        });
        let menu = BETWEEN
            .scope(
                Mutex::new(Some(change)),
                store.set_picks(WEEK, &picks, today),
            )
            .await
            .unwrap_or_else(|e| {
                panic!("the save holds the write lock, so it lands: {}", e.message)
            });
        let change = change_rx
            .await
            .expect("the Plan change should have run between the save's check and its write");
        let busy = change.expect_err(
            "the Plan change can't write while the save holds the write lock, \
             or the save would apply the old limit",
        );
        assert!(busy.to_string().contains("(code: 5)"), "{busy}");
        assert_eq!((menu.picks.len(), menu.pick_limit), (3, 3));

        // The Plan now allows 2 (as when the Plan change lands first): the same save gets the person's error.
        store.save_plan(&plan(2)).await.unwrap();
        let err = store.set_picks(WEEK, &picks, today).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::Invalid);
        assert_eq!(err.message, "your Plan allows 2 recipes per week");
        assert_eq!(store.menu(WEEK).await.unwrap().picks.len(), 3);
    }
}
