//! `hellofork-dev`: calls any core API method with JSON and prints the JSON answer, for live checks on any
//! machine (no Tauri, no front end).
//!
//!   hellofork-dev methods
//!   hellofork-dev call menu.getMenu '{"week":"2026-W49"}'
//!   hellofork-dev schema RecipeDraft
//!   hellofork-dev run claude "Write one dinner recipe." --schema RecipeDraft
//!   hellofork-dev phone --web-dist dist
//!
//! `call` prints the result on stdout and exits 0, or prints the error (`{"code":...,"message":...}`) on
//! stdout and exits 1.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use hellofork_core::agent::{AgentRunner, RunRequest};
use hellofork_core::types::AgentKind;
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
    /// The yt-dlp Video import runs (default: yt-dlp on PATH or in the usual install folders).
    #[arg(long, global = true)]
    yt_dlp: Option<PathBuf>,
    /// The ffmpeg Video import runs (default: `<data dir>/bin/ffmpeg`, downloaded on first use).
    #[arg(long, global = true)]
    ffmpeg: Option<PathBuf>,
    /// The built screens the Phone companion serves (default: the copy built into this binary).
    #[arg(long, global = true)]
    web_dist: Option<PathBuf>,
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
    /// Import a recipe video onto a week's Menu and wait for the import to end (`videoImport.start` only starts
    /// it, and this process would exit before it finished). Prints the final Job.
    ImportVideo {
        url: String,
        /// The week, e.g. 2026-W49 (default: this week).
        week: Option<String>,
    },
    /// Run the Phone companion (`phone.start`) until the process is stopped, printing its URL and QR code.
    Phone,
    /// List every core API method (`*` marks the desktop-only ones).
    Methods,
    /// Rebuild the bundled nutrition table from USDA FoodData Central's CSV downloads (unzipped SR Legacy and
    /// Foundation Foods folders) and print it; see `crates/hellofork-core/data/USDA.md`.
    UsdaTable {
        sr_legacy: PathBuf,
        foundation: PathBuf,
    },
    /// Print the JSON Schema of an Agent output (RecipeDraft, MenuDraft), or `contract` for every type.
    Schema { name: String },
    /// Run a prompt on the person's Agent (claude, codex, gemini) through the Agent runner and print the answer.
    Run {
        agent: String,
        prompt: String,
        /// Validate the answer against this Agent output schema (RecipeDraft, MenuDraft), with one retry.
        #[arg(long)]
        schema: Option<String>,
        /// Files the Agent reads (repeatable).
        #[arg(long = "file")]
        files: Vec<PathBuf>,
    },
}

fn print(v: &Value) {
    println!("{}", serde_json::to_string_pretty(v).expect("JSON prints"));
}

#[tokio::main]
async fn main() -> anyhow::Result<ExitCode> {
    let cli = Cli::parse();
    let config = CoreConfig {
        yt_dlp: cli.yt_dlp,
        ffmpeg: cli.ffmpeg,
        web_dist: cli.web_dist,
        ..CoreConfig::new(cli.data_dir)
    };
    match cli.command {
        Command::Call { method, args } => {
            let args: Value = serde_json::from_str(&args)
                .map_err(|e| anyhow::anyhow!("the arguments are not JSON: {e}"))?;
            let core = Core::new(config);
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
        Command::ImportVideo { url, week } => {
            let core = Core::new(config);
            let week = week
                .unwrap_or_else(|| hellofork_core::weeks::week_id(hellofork_core::weeks::today()));
            let result = async {
                let store = core.store().await?;
                hellofork_core::video::import_now(store, &core.video_importer(), &url, &week).await
            }
            .await;
            match result {
                Ok(job) => {
                    print(&serde_json::to_value(&job)?);
                    Ok(if job.status == hellofork_core::types::JobStatus::Failed {
                        ExitCode::FAILURE
                    } else {
                        ExitCode::SUCCESS
                    })
                }
                Err(e) => {
                    print(&serde_json::to_value(&e)?);
                    Ok(ExitCode::FAILURE)
                }
            }
        }
        Command::Phone => {
            let core = Core::new(config);
            match core.call("phone.start", Value::Null).await {
                Ok(v) => {
                    print(&v);
                    eprintln!("Phone companion running; stop this process to stop it.");
                    std::future::pending::<()>().await;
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
        Command::Run {
            agent,
            prompt,
            schema: schema_name,
            files,
        } => {
            let kind: AgentKind = serde_json::from_value(Value::String(agent.clone()))
                .map_err(|_| anyhow::anyhow!("unknown agent {agent}: claude, codex or gemini"))?;
            let schema = match schema_name.as_deref() {
                Some(name) => Some(schema::agent_output(name).ok_or_else(|| {
                    anyhow::anyhow!(
                        "unknown schema {name}: one of {}",
                        schema::AGENT_OUTPUTS.join(", ")
                    )
                })?),
                None => None,
            };
            let req = RunRequest {
                prompt: &prompt,
                schema: schema.as_ref(),
                files: &files,
                allowed_tools: &[],
            };
            match AgentRunner::from_env().run(kind, req).await {
                Ok(out) => {
                    eprintln!("attempts: {}", out.attempts);
                    print(&out.value);
                    Ok(ExitCode::SUCCESS)
                }
                Err(e) => {
                    print(&serde_json::to_value(&e)?);
                    Ok(ExitCode::FAILURE)
                }
            }
        }
        Command::UsdaTable {
            sr_legacy,
            foundation,
        } => {
            print!(
                "{}",
                hellofork_core::nutrition::build::build(&sr_legacy, &foundation)?
            );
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
