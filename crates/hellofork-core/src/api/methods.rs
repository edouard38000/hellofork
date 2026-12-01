//! The method table: name → typed method. The names match `CoreMethod` in `src/contract.ts` and
//! `src/data/fixtures/methods.json` (a test on each side checks it).

use serde::de::DeserializeOwned;
use serde_json::Value;

use super::Core;
use crate::error::{CoreError, ErrorCode, Result};
#[allow(unused_imports)]
use crate::types::*;

fn parse_args<T: DeserializeOwned>(method: &str, args: Value) -> Result<T> {
    let args = if args.is_null() {
        Value::Object(Default::default())
    } else {
        args
    };
    serde_json::from_value(args)
        .map_err(|e| CoreError::new(ErrorCode::InvalidArgs, format!("{method}: {e}")))
}

macro_rules! core_methods {
    ( $( $name:literal => $func:ident ( $( $field:ident : $ty:ty ),* ) ; )* ) => {
        /// Every core API method, in contract order.
        pub const METHOD_NAMES: &[&str] = &[ $( $name ),* ];

        impl Core {
            /// Calls a core API method by name with its JSON arguments (an object of named parameters, or
            /// `null` for none) and returns its JSON result.
            pub async fn call(&self, method: &str, args: Value) -> Result<Value> {
                match method {
                    $( $name => {
                        #[derive(serde::Deserialize)]
                        #[serde(rename_all = "camelCase", deny_unknown_fields)]
                        struct Args { $( $field: $ty ),* }
                        let Args { $( $field ),* } = parse_args::<Args>($name, args)?;
                        Ok(serde_json::to_value(self.$func( $( $field ),* ).await?)?)
                    } )*
                    other => Err(CoreError::new(ErrorCode::UnknownMethod, format!("unknown method {other}"))),
                }
            }
        }
    };
}

core_methods! {
    // Agent (ticket #5)
    "agent.detectAll" => detect_agents();
    "agent.detect" => detect_agent(kind: AgentKind);
    "agent.install" => install_agent(kind: AgentKind);
    "agent.signIn" => sign_in_agent(kind: AgentKind);
    "agent.checkInstacart" => check_instacart(kind: AgentKind);
    "agent.listStores" => list_stores(kind: AgentKind, postal_code: String);
    // Settings (tickets #3, #5, #12)
    "settings.get" => get_settings();
    "settings.update" => update_settings(patch: SettingsPatch);
    "settings.openExternal" => open_external(url: String);
    // Plan/Menu (tickets #3, #8, #11, #112)
    "menu.getPlan" => get_plan();
    "menu.savePlan" => save_plan(plan: Plan);
    "menu.listWeeks" => list_weeks();
    "menu.getMenu" => get_menu(week: WeekId);
    "menu.writeMenu" => write_menu(week: WeekId);
    "menu.setPicks" => set_picks(week: WeekId, picks: Vec<RecipeId>);
    "menu.swapCard" => swap_card(week: WeekId, recipe_id: RecipeId);
    "menu.listPastWeeks" => list_past_weeks();
    "menu.addToWeek" => add_to_week(recipe_id: RecipeId, week: WeekId);
    "menu.markOrdered" => mark_ordered(week: WeekId, ordered: bool);
    // Price estimates (ticket #107)
    "menu.priceEstimate" => price_estimate(people: u8, recipes_per_week: u8);
    // Recipe (tickets #3, #9)
    "recipe.get" => get_recipe(id: RecipeId);
    "recipe.write" => write_recipe(id: RecipeId);
    "recipe.scale" => scale_recipe(id: RecipeId, people: u8);
    "recipe.markCooked" => mark_cooked(id: RecipeId, week: WeekId, cooked: bool);
    "recipe.keepAwake" => keep_awake(on: bool);
    // Box/Order (tickets #7, #10)
    "order.getBox" => get_box(week: WeekId);
    "order.setPantry" => set_pantry(week: WeekId, line_id: String, pantry: bool);
    "order.setChecked" => set_checked(week: WeekId, line_id: String, checked: bool);
    "order.start" => start_order(week: WeekId);
    "order.answer" => answer_order(job_id: String, answer: CartAnswer);
    "order.getResult" => get_order_result(week: WeekId);
    "order.storeList" => store_list(week: WeekId);
    // Video import (ticket #12)
    "videoImport.start" => start_video_import(url: String, week: WeekId);
    "videoImport.list" => list_video_imports();
    "videoImport.addToBox" => add_imported_to_box(recipe_id: RecipeId, week: WeekId, swap_out: Option<RecipeId>);
    // Cookbook and Ratings (ticket #108)
    "cookbook.list" => list_cookbook();
    "cookbook.get" => cookbook_status(recipe_id: RecipeId);
    "cookbook.save" => save_to_cookbook(recipe_id: RecipeId);
    "cookbook.unsave" => unsave_from_cookbook(recipe_id: RecipeId);
    "cookbook.putOnWeek" => put_on_week(recipe_id: RecipeId, week: WeekId, swap_out: Option<RecipeId>);
    "recipe.rate" => rate_recipe(id: RecipeId, stars: u8);
    // Share and print (ticket #109)
    "recipe.shareText" => recipe_share_text(id: RecipeId, people: u8);
    // Similar recipes (ticket #110)
    "recipe.similar" => similar_recipes(id: RecipeId);
    // Phone companion (ticket #13)
    "phone.start" => start_phone(address: Option<String>);
    "phone.stop" => stop_phone();
    "phone.status" => phone_status();
    // Jobs (every long-running service)
    "jobs.get" => get_job(id: String);
}

/// Methods the Phone companion refuses: onboarding, Settings, Order and the companion itself stay on the
/// desktop (spec, "Phone companion").
pub const DESKTOP_ONLY: &[&str] = &[
    "agent.detectAll",
    "agent.detect",
    "agent.install",
    "agent.signIn",
    "agent.checkInstacart",
    "agent.listStores",
    "settings.update",
    "settings.openExternal",
    "menu.savePlan",
    "recipe.keepAwake",
    "order.start",
    "order.answer",
    "videoImport.start",
    "phone.start",
    "phone.stop",
];

pub fn allowed_on_phone(method: &str) -> bool {
    METHOD_NAMES.contains(&method) && !DESKTOP_ONLY.contains(&method)
}
