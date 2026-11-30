//! `hellofork-dev`: calls any core API method with JSON and prints the JSON answer, for live checks on any
//! machine (no Tauri, no front end).
//!
//!   hellofork-dev methods
//!   hellofork-dev call menu.getMenu '{"week":"2026-W49"}'
//!   hellofork-dev schema RecipeDraft
//!
//! `call` prints the result on stdout and exits 0, or prints the error (`{"code":...,"message":...}`) on
//! stdout and exits 1.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use hellofork_core::{Core, CoreConfig, api, schema};
use serde_json::Value;

#[derive(Parser)]
#[command(
    name = "hellofork-dev",
    about = "Call HelloFork's core API from the command line"
)]
struct Cli {
    /// The data folder the core uses (default: ./.hellofork-dev).
    #[arg(long, global = true, default_value = ".hellofork-dev")]
    data_dir: PathBuf,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Call one core API method, e.g. `call menu.getMenu '{"week":"2026-W49"}'`.
    Call {
        method: String,
        /// The arguments as a JSON object (default: none).
        #[arg(default_value = "null")]
        args: String,
    },
    /// List every core API method (`*` marks the desktop-only ones).
    Methods,
    /// Print the JSON Schema of an Agent output (RecipeDraft, MenuDraft), or `contract` for every type.
    Schema { name: String },
}

fn print(v: &Value) {
    println!("{}", serde_json::to_string_pretty(v).expect("JSON prints"));
}

#[tokio::main]
async fn main() -> anyhow::Result<ExitCode> {
    let cli = Cli::parse();
    match cli.command {
        Command::Call { method, args } => {
            let args: Value = serde_json::from_str(&args)
                .map_err(|e| anyhow::anyhow!("the arguments are not JSON: {e}"))?;
            let core = Core::new(CoreConfig {
                data_dir: cli.data_dir,
            });
            match core.call(&method, args).await {
                Ok(v) => {
                    print(&v);
                    Ok(ExitCode::SUCCESS)
                }
                Err(e) => {
                    print(&serde_json::to_value(&e)?);
                    Ok(ExitCode::FAILURE)
                }
            }
        }
        Command::Methods => {
            for m in api::METHOD_NAMES {
                let mark = if api::allowed_on_phone(m) { "" } else { " *" };
                println!("{m}{mark}");
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Schema { name } => {
            let s = if name == "contract" {
                Some(schema::contract())
            } else {
                schema::agent_output(&name)
            };
            match s {
                Some(s) => {
                    print(&s);
                    Ok(ExitCode::SUCCESS)
                }
                None => anyhow::bail!(
                    "unknown schema {name}: one of {} or contract",
                    schema::AGENT_OUTPUTS.join(", ")
                ),
            }
        }
    }
}
