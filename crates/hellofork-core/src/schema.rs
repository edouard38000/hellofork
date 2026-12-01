//! JSON Schemas, generated from the types with schemars.
//!
//! - [`agent_output`]: what the Agent must return (validated before use, one retry with the error).
//! - [`contract`]: every contract type, committed as `src/data/schemas/contract.schema.json` so the TS test
//!   can validate the shared fixtures against the Rust shape (`UPDATE_SCHEMAS=1 cargo test` rewrites it).

use schemars::{JsonSchema, generate::SchemaSettings};
use serde_json::{Map, Value};

use crate::error::CoreError;
use crate::types::*;

fn schema<T: JsonSchema>() -> Value {
    SchemaSettings::draft2020_12()
        .into_generator()
        .into_root_schema_for::<T>()
        .to_value()
}

/// The Agent outputs, by name: `RecipeDraft` (a full Recipe) and `MenuDraft` (Menu cards or a swap card).
pub const AGENT_OUTPUTS: &[&str] = &["RecipeDraft", "MenuDraft"];

/// The JSON Schema of an Agent output (see [`AGENT_OUTPUTS`]), in strict form: every object lists all its
/// properties as required (optional ones are nullable, never absent), allows no other keys, and carries no
/// schemars-only `format`s. That is what strict structured-output modes (Codex `--output-schema`, Claude
/// `--json-schema`) accept.
pub fn agent_output(name: &str) -> Option<Value> {
    let mut s = match name {
        "RecipeDraft" => schema::<RecipeDraft>(),
        "MenuDraft" => schema::<MenuDraft>(),
        _ => return None,
    };
    make_strict(&mut s);
    Some(s)
}

fn make_strict(v: &mut Value) {
    match v {
        Value::Object(o) => {
            o.remove("format");
            if let Some(Value::Object(props)) = o.get("properties") {
                let names: Vec<Value> = props.keys().cloned().map(Value::String).collect();
                o.insert("required".into(), Value::Array(names));
                o.insert("additionalProperties".into(), Value::Bool(false));
            }
            for (key, child) in o.iter_mut() {
                // `properties` maps names to schemas: recurse into each schema, not the map itself.
                if key == "properties" || key == "$defs" {
                    if let Value::Object(m) = child {
                        m.values_mut().for_each(make_strict);
                    }
                } else {
                    make_strict(child);
                }
            }
        }
        Value::Array(a) => a.iter_mut().for_each(make_strict),
        _ => {}
    }
}

/// Every contract type's schema, keyed by its TS name.
pub fn contract() -> Value {
    let mut all = Map::new();
    let mut add = |name: &str, s: Value| {
        all.insert(name.to_string(), s);
    };
    add("Plan", schema::<Plan>());
    // ticket #148: the Recipes the core hands the screens carry Step pictures.
    add("Recipe", with_step_picture(schema::<Recipe>()));
    add("RecipeDraft", schema::<RecipeDraft>());
    add("ScaledRecipe", with_step_picture(schema::<ScaledRecipe>()));
    add("RecipeCard", schema::<RecipeCard>());
    add("MenuDraft", schema::<MenuDraft>());
    add("Menu", schema::<Menu>());
    add("WeekSummary", schema::<WeekSummary>());
    add("PastWeek", schema::<PastWeek>());
    add("AddToBox", schema::<AddToBox>());
    add("Box", schema::<WeekBox>());
    add("OrderResult", schema::<OrderResult>());
    add("StoreList", schema::<StoreList>());
    add("Store", schema::<Store>());
    add("StoreListing", schema::<StoreListing>());
    add("DishPicture", schema::<DishPicture>());
    add("Settings", schema::<Settings>());
    add("SettingsPatch", schema::<SettingsPatch>());
    add("AgentStatus", schema::<AgentStatus>());
    add("AgentAction", schema::<AgentAction>());
    add("ReachCheck", schema::<ReachCheck>());
    add("Companion", schema::<Companion>());
    add("Job", schema::<Job>());
    add("CoreError", schema::<CoreError>());
    // Ticket #108: the Cookbook and Ratings.
    add("CookbookStatus", schema::<CookbookStatus>());
    add("CookbookEntry", schema::<CookbookEntry>());
    // ticket #148: Step pictures.
    add("StepPicture", schema::<StepPicture>());
    Value::Object(all)
}

// ----- ticket #148: Step pictures
/// `schema` (a [`Recipe`] or [`ScaledRecipe`]) with `Step.picture` added. The field is set by the core and never part
/// of what the Agent returns, so the derived schemas leave it out (`#[schemars(skip)]`, which keeps it out of the
/// schema the Agent is shown); the screens' contract has it, so the shared fixtures are checked against its shape.
fn with_step_picture(mut schema_value: Value) -> Value {
    let mut picture = schema::<StepPicture>();
    if let Some(p) = picture.as_object_mut() {
        p.remove("$schema");
        p.remove("title");
    }
    if let Some(defs) = schema_value.get_mut("$defs").and_then(Value::as_object_mut) {
        if let Some(props) = defs
            .get_mut("Step")
            .and_then(|s| s.get_mut("properties"))
            .and_then(Value::as_object_mut)
        {
            props.insert(
                "picture".into(),
                serde_json::json!({
                    "description": "The step's picture (ticket #148), worked out by the core on each read; absent when the step names neither a tool nor a known ingredient.",
                    "anyOf": [{ "$ref": "#/$defs/StepPicture" }, { "type": "null" }]
                }),
            );
        }
        defs.insert("StepPicture".into(), picture);
    }
    schema_value
}
// ----- end ticket #148
