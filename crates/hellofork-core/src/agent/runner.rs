//! Running one Agent CLI: prompt in on stdin, one answer out, validated against a JSON Schema with one retry.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;

use super::detect::{Finder, parse_version};
use super::prompts::{FILES, JSON_ONLY, JSON_RETRY, SIGNED_IN_CHECK};
use super::spec;
use crate::error::{CoreError, ErrorCode, Result};
use crate::store::Store;
use crate::types::AgentKind;

/// One Agent run.
#[derive(Debug, Clone, Copy)]
pub struct RunRequest<'a> {
    /// The task, usually rendered from a file in `prompts/`.
    pub prompt: &'a str,
    /// When set, the answer must be one JSON document matching this schema (one retry with the error).
    pub schema: Option<&'a Value>,
    /// Files the Agent reads (video frames, captions): listed in the prompt, and their folders opened to it.
    pub files: &'a [PathBuf],
    /// The only tools the run should use (e.g. Instacart's retailers tool). Claude Code only; empty leaves the
    /// person's Claude Code as it is. A non-empty list makes three flags ([`claude_tool_args`]):
    ///
    /// - `--tools`: the built-in tools it names, plus `ToolSearch` when it names an MCP tool (Claude Code defers
    ///   MCP tools behind ToolSearch), and no other built-in tool (no Bash, Read, Write, WebFetch...);
    /// - `--allowedTools`: the list itself, pre-approved so `-p` doesn't refuse them ([`NO_TOOLS`]: none);
    /// - `--disallowedTools`: the claude.ai Instacart tools ([`CLAUDE_INSTACART_TOOLS`]) it doesn't name, so an
    ///   Order run sees the cart tool alone and the Store list never sees the cart tool.
    ///
    /// `--allowedTools` alone only pre-approves: it takes no tool away. Other MCP servers' tools (the person's
    /// other connectors) can't be named in advance and stay listed; in a `-p` run they are refused unless the
    /// person's own Claude settings already allow them. Codex CLI and Gemini CLI get no tool list at all: there
    /// the prompt is the only limit.
    pub allowed_tools: &'a [&'a str],
}

/// [`RunRequest::allowed_tools`] for a run that must use no tool at all (Claude Code: `--tools ""` and every
/// Instacart tool denied, nothing pre-approved), e.g. rewriting an Order's report.
pub const NO_TOOLS: &[&str] = &[""];

/// Claude Code's names for the claude.ai Instacart connector's tools.
pub const CLAUDE_INSTACART_TOOLS: [&str; 3] = [
    "mcp__claude_ai_Instacart__cart",
    "mcp__claude_ai_Instacart__retailers",
    "mcp__claude_ai_Instacart__search_products",
];

/// The Claude Code flags that hold a run to `allowed`: see [`RunRequest::allowed_tools`]. Empty for an empty list.
pub fn claude_tool_args(allowed: &[&str]) -> Vec<String> {
    if allowed.is_empty() {
        return Vec::new();
    }
    let allowed: Vec<&str> = allowed.iter().copied().filter(|t| !t.is_empty()).collect();
    // A permission rule such as `Read(//frames/**)` pre-approves the tool on those paths only; `--tools` takes the
    // tool's bare name.
    let mut builtin: Vec<&str> = Vec::new();
    for t in allowed.iter().filter(|t| !t.starts_with("mcp__")) {
        let name = t.split('(').next().unwrap_or(t);
        if !builtin.contains(&name) {
            builtin.push(name);
        }
    }
    if allowed.iter().any(|t| t.starts_with("mcp__")) && !builtin.contains(&"ToolSearch") {
        builtin.push("ToolSearch");
    }
    let denied: Vec<&str> = CLAUDE_INSTACART_TOOLS
        .iter()
        .copied()
        .filter(|t| !allowed.contains(t))
        .collect();
    let mut a = vec!["--tools".to_string(), builtin.join(",")];
    if !allowed.is_empty() {
        a.push("--allowedTools".into());
        a.push(allowed.join(","));
    }
    if !denied.is_empty() {
        a.push("--disallowedTools".into());
        a.push(denied.join(","));
    }
    // A run that may use no MCP tool loads no MCP server: a person's own servers can fill most of the context
    // window before the prompt (373k tokens on the demo Mac), and one video frame then overflows it.
    if !allowed.iter().any(|t| t.starts_with("mcp__")) {
        a.push("--strict-mcp-config".into());
    }
    a
}

impl<'a> RunRequest<'a> {
    pub fn new(prompt: &'a str) -> Self {
        Self {
            prompt,
            schema: None,
            files: &[],
            allowed_tools: &[],
        }
    }
}

/// What a run returned.
#[derive(Debug, Clone, PartialEq)]
pub struct RunOutput {
    /// The validated JSON document, or the answer text as a JSON string for a run without a schema.
    pub value: Value,
    /// The Agent's raw answer text (of the last attempt).
    pub text: String,
    /// The tools the Agent listed in its init event (Claude Code; empty for the others).
    pub tools: Vec<String>,
    /// The MCP servers (connectors) the Agent listed in its init event, with their status (Claude Code).
    pub mcp_servers: Vec<McpServer>,
    /// 1, or 2 after the retry.
    pub attempts: u8,
}

/// Runs the person's Agent CLIs. Cheap to build: [`AgentRunner::from_env`] for the app, `with_finder` in tests.
#[derive(Debug, Clone)]
pub struct AgentRunner {
    finder: Finder,
    /// Longest a task run may take (writing a full Recipe, an Order).
    pub timeout: Duration,
    /// Longest a check (signed in, Instacart reach, version) may take.
    pub check_timeout: Duration,
    /// The store each live run is recorded in while it runs ([`crate::jobs::end_left_behind_runs`] ends what a
    /// crash or a force quit left running). `None`: runs aren't recorded.
    runs: Option<Store>,
}

/// One MCP server (a claude.ai connector, a plugin) as Claude Code's init event lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServer {
    pub name: String,
    /// "connected", "pending", "needs-auth", "failed"...
    pub status: String,
}

struct Attempt {
    text: String,
    tools: Vec<String>,
    mcp_servers: Vec<McpServer>,
}

/// Runs `prompt` on the person's `kind` Agent and returns its answer: the JSON document matching `schema`
/// (validated, one retry with the error), or the answer text as a JSON string when `schema` is `None`.
/// The entry point for every ticket that asks the Agent for something (#8 Menu, #9 Recipe, #10 Order,
/// #12 Video import).
pub async fn run_agent(
    kind: AgentKind,
    prompt: &str,
    schema: Option<&Value>,
    files: &[PathBuf],
) -> Result<Value> {
    let req = RunRequest {
        prompt,
        schema,
        files,
        allowed_tools: &[],
    };
    AgentRunner::from_env()
        .run(kind, req)
        .await
        .map(|o| o.value)
}

/// The JSON Schema of `T` (schemars), for [`RunRequest::schema`].
pub fn schema_of<T: JsonSchema>() -> Value {
    schemars::schema_for!(T).to_value()
}

impl AgentRunner {
    pub fn from_env() -> Self {
        Self::with_finder(Finder::from_env())
    }

    pub fn with_finder(finder: Finder) -> Self {
        Self {
            finder,
            timeout: Duration::from_secs(15 * 60),
            check_timeout: Duration::from_secs(90),
            runs: None,
        }
    }

    /// Records each live run (its process, and so its group) in `store` while it runs, so the next start ends a
    /// run HelloFork didn't live to end ([`crate::jobs::end_left_behind_runs`]).
    pub fn recording_runs_in(mut self, store: Option<Store>) -> Self {
        self.runs = store;
        self
    }

    pub fn finder(&self) -> &Finder {
        &self.finder
    }

    /// The Agent's binary, or `agent_not_installed`.
    pub fn binary(&self, kind: AgentKind) -> Result<PathBuf> {
        // Demo mode has no CLI: nothing is ever spawned for it (its answers come from `super::demo`).
        if kind == AgentKind::Demo {
            return Err(super::demo::needs_real_agent());
        }
        let s = spec(kind);
        self.finder.find(s.binary).ok_or_else(|| {
            CoreError::new(
                ErrorCode::AgentNotInstalled,
                format!(
                    "{} is not installed (no `{}` on PATH, in the usual install folders or in the Claude desktop app).",
                    s.label, s.binary
                ),
            )
        })
    }

    /// `<binary> --version`, parsed ("2.4.0").
    pub async fn version(&self, kind: AgentKind) -> Option<String> {
        let bin = self.binary(kind).ok()?;
        let mut cmd = Command::new(&bin);
        cmd.arg("--version")
            .env("PATH", self.finder.child_path(&bin))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let out = tokio::time::timeout(Duration::from_secs(30), cmd.output())
            .await
            .ok()?
            .ok()?;
        let text = String::from_utf8_lossy(&out.stdout).to_string()
            + &String::from_utf8_lossy(&out.stderr);
        parse_version(&text)
    }

    /// The tiny "say ok" run that proves the Agent runs signed in. Claude's answer also lists its tools.
    pub async fn signed_in_check(&self, kind: AgentKind) -> Result<RunOutput> {
        let bin = self.binary(kind)?;
        let prompt = SIGNED_IN_CHECK.render(&[]);
        let req = RunRequest::new(&prompt);
        let a = self
            .attempt(kind, &bin, &prompt, &req, self.check_timeout)
            .await?;
        if !a.text.to_lowercase().contains("ok") {
            return Err(failed(
                kind,
                &format!("it didn't say ok ({})", truncate(a.text.trim(), 200)),
            ));
        }
        Ok(RunOutput {
            value: Value::String(a.text.clone()),
            text: a.text,
            tools: a.tools,
            mcp_servers: a.mcp_servers,
            attempts: 1,
        })
    }

    /// Runs one request: the prompt (plus the file list and the JSON-only instruction), then validation and,
    /// on failure, one retry that shows the Agent its previous answer and the error.
    pub async fn run(&self, kind: AgentKind, req: RunRequest<'_>) -> Result<RunOutput> {
        self.run_with_timeout(kind, req, self.timeout).await
    }

    pub(crate) async fn run_with_timeout(
        &self,
        kind: AgentKind,
        req: RunRequest<'_>,
        timeout: Duration,
    ) -> Result<RunOutput> {
        let bin = self.binary(kind)?;
        let prompt = full_prompt(&req);
        let first = self.attempt(kind, &bin, &prompt, &req, timeout).await?;
        let Some(schema) = req.schema else {
            if first.text.trim().is_empty() {
                return Err(failed(kind, "it answered nothing"));
            }
            return Ok(RunOutput {
                value: Value::String(first.text.clone()),
                text: first.text,
                tools: first.tools,
                mcp_servers: first.mcp_servers,
                attempts: 1,
            });
        };
        let error = match check(&first.text, schema) {
            Ok(value) => {
                return Ok(RunOutput {
                    value,
                    text: first.text,
                    tools: first.tools,
                    mcp_servers: first.mcp_servers,
                    attempts: 1,
                });
            }
            Err(e) => e,
        };
        let retry = format!(
            "{prompt}\n\n{}",
            JSON_RETRY.render(&[
                ("error", &error),
                ("previous", &truncate(first.text.trim(), 6_000)),
            ])
        );
        let second = self.attempt(kind, &bin, &retry, &req, timeout).await?;
        match check(&second.text, schema) {
            Ok(value) => Ok(RunOutput {
                value,
                text: second.text,
                tools: if second.tools.is_empty() {
                    first.tools
                } else {
                    second.tools
                },
                mcp_servers: if second.mcp_servers.is_empty() {
                    first.mcp_servers
                } else {
                    second.mcp_servers
                },
                attempts: 2,
            }),
            Err(e) => Err(failed(
                kind,
                &format!("its answer still didn't match after one retry ({e})"),
            )),
        }
    }

    /// [`run`](Self::run) with `T`'s schema, parsed into `T`.
    pub async fn run_json<T: DeserializeOwned + JsonSchema>(
        &self,
        kind: AgentKind,
        prompt: &str,
        files: &[PathBuf],
        allowed_tools: &[&str],
    ) -> Result<(T, RunOutput)> {
        self.run_json_with_timeout(kind, prompt, files, allowed_tools, self.timeout)
            .await
    }

    pub(crate) async fn run_json_with_timeout<T: DeserializeOwned + JsonSchema>(
        &self,
        kind: AgentKind,
        prompt: &str,
        files: &[PathBuf],
        allowed_tools: &[&str],
        timeout: Duration,
    ) -> Result<(T, RunOutput)> {
        let schema = schema_of::<T>();
        let req = RunRequest {
            prompt,
            schema: Some(&schema),
            files,
            allowed_tools,
        };
        let out = self.run_with_timeout(kind, req, timeout).await?;
        let typed = serde_json::from_value(out.value.clone())
            .map_err(|e| failed(kind, &format!("its answer didn't parse ({e})")))?;
        Ok((typed, out))
    }

    /// One subprocess run of the Agent CLI.
    async fn attempt(
        &self,
        kind: AgentKind,
        bin: &Path,
        prompt: &str,
        req: &RunRequest<'_>,
        timeout: Duration,
    ) -> Result<Attempt> {
        let label = spec(kind).label;
        let work = std::env::temp_dir().join("hellofork-agent");
        std::fs::create_dir_all(&work)
            .map_err(|e| CoreError::internal(format!("agent work folder: {e}")))?;
        let last_message = TempFile(work.join(format!("codex-last-{}.txt", unique())));

        let mut cmd = Command::new(bin);
        cmd.args(agent_args(kind, req, &last_message.0))
            .current_dir(&work)
            .env("PATH", self.finder.child_path(bin))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        // Its own process group, so the processes the CLI starts (Node, MCP servers, shells) end with it.
        #[cfg(unix)]
        cmd.process_group(0);
        let mut child = cmd.spawn().map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                CoreError::new(
                    ErrorCode::AgentNotInstalled,
                    format!("{label} is not installed."),
                )
            } else {
                CoreError::internal(format!("couldn't start {label}: {e}"))
            }
        })?;
        // The watchdog ends the group if HelloFork dies without running this guard (a crash, a force quit).
        #[cfg(unix)]
        let watchdog = child.id().and_then(start_watchdog);
        #[cfg(not(unix))]
        let watchdog = None;
        let mut group = RunGuard {
            pid: child.id(),
            watchdog,
            runs: None,
        };
        if let (Some(store), Some(pid)) = (&self.runs, group.pid)
            && let Some(started) = crate::jobs::process_started(pid)
            // Best effort: an unrecorded run still ends with this guard or the watchdog.
            && crate::jobs::record_agent_run(store, pid, started).await.is_ok()
        {
            group.runs = Some((store.clone(), started));
        }
        if let Some(mut stdin) = child.stdin.take() {
            let input = prompt.as_bytes().to_vec();
            // Written alongside the reads, so a long prompt can't deadlock against a full stdout pipe.
            tokio::spawn(async move {
                let _ = stdin.write_all(&input).await;
                let _ = stdin.shutdown().await;
            });
        }
        let stdout_task = read_all(child.stdout.take());
        let stderr_task = read_all(child.stderr.take());
        let status = match tokio::time::timeout(timeout, child.wait()).await {
            Ok(Ok(status)) => status,
            Ok(Err(e)) => return Err(CoreError::internal(format!("{label} run: {e}"))),
            Err(_) => {
                let _ = child.start_kill();
                return Err(CoreError::new(
                    ErrorCode::AgentFailed,
                    format!(
                        "{label} didn't answer within {} minutes.",
                        timeout.as_secs().div_ceil(60)
                    ),
                ));
            }
        };
        // The CLI has exited: end anything it left running, which also closes the pipes it may still hold.
        drop(group);
        let grace = Duration::from_secs(5);
        let stdout = tokio::time::timeout(grace, stdout_task)
            .await
            .ok()
            .and_then(Result::ok)
            .unwrap_or_default();
        let stderr = tokio::time::timeout(grace, stderr_task)
            .await
            .ok()
            .and_then(Result::ok)
            .unwrap_or_default();
        let last = std::fs::read_to_string(&last_message.0).unwrap_or_default();

        let parsed = match kind {
            AgentKind::Claude => parse_claude(&stdout),
            AgentKind::Codex => parse_codex(&stdout, &last),
            AgentKind::Demo => Parsed {
                text: String::new(),
                tools: Vec::new(),
                mcp_servers: Vec::new(),
                error: Some("Demo mode runs no Agent CLI".into()),
            },
            AgentKind::Gemini => Parsed {
                text: stdout.trim().to_string(),
                tools: Vec::new(),
                mcp_servers: Vec::new(),
                error: (!status.success())
                    .then(|| format!("gemini exited with {status}: {}", stderr.trim())),
            },
        };
        if let Some(error) = &parsed.error {
            // The CLI's own error message: its words are about this run, so broader sign-in words count.
            return Err(classify(kind, error, &stderr));
        }
        if parsed.text.trim().is_empty() {
            let mut detail = stderr.clone();
            detail.push('\n');
            detail.push_str(&stdout);
            return Err(classify(kind, "", &detail));
        }
        Ok(Attempt {
            text: parsed.text,
            tools: parsed.tools,
            mcp_servers: parsed.mcp_servers,
        })
    }
}

/// The command-line arguments for one run (the prompt itself goes in on stdin).
fn agent_args(kind: AgentKind, req: &RunRequest<'_>, last_message: &Path) -> Vec<String> {
    let mut dirs: Vec<String> = Vec::new();
    for f in req.files {
        if let Some(d) = f.parent().map(|d| d.to_string_lossy().to_string())
            && !dirs.contains(&d)
        {
            dirs.push(d);
        }
    }
    match kind {
        AgentKind::Claude => {
            let mut a: Vec<String> = ["-p", "--output-format", "stream-json", "--verbose"]
                .map(String::from)
                .to_vec();
            a.extend(claude_tool_args(req.allowed_tools));
            for d in dirs {
                a.push("--add-dir".into());
                a.push(d);
            }
            a
        }
        AgentKind::Codex => {
            let mut a = vec!["exec".to_string()];
            let images: Vec<String> = req
                .files
                .iter()
                .filter(|f| is_image(f))
                .map(|f| f.to_string_lossy().to_string())
                .collect();
            if !images.is_empty() {
                a.push(format!("--image={}", images.join(",")));
            }
            a.extend(
                [
                    "--json",
                    "--skip-git-repo-check",
                    "--sandbox",
                    "read-only",
                    "--output-last-message",
                ]
                .map(String::from),
            );
            a.push(last_message.to_string_lossy().to_string());
            a.push("-".into());
            a
        }
        // Never spawned: `AgentRunner::binary` refuses Demo first.
        AgentKind::Demo => Vec::new(),
        AgentKind::Gemini => {
            let mut a = vec![
                "-p".to_string(),
                "Follow the instructions given above.".to_string(),
            ];
            if !dirs.is_empty() {
                a.push("--include-directories".into());
                a.push(dirs.join(","));
            }
            a
        }
    }
}

fn is_image(p: &Path) -> bool {
    matches!(
        p.extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("jpg" | "jpeg" | "png" | "webp" | "gif")
    )
}

fn full_prompt(req: &RunRequest<'_>) -> String {
    let mut prompt = req.prompt.trim_end().to_string();
    if !req.files.is_empty() {
        let list: Vec<String> = req
            .files
            .iter()
            .map(|f| format!("- {}", f.display()))
            .collect();
        prompt.push_str("\n\n");
        prompt.push_str(&FILES.render(&[("files", &list.join("\n"))]));
    }
    if let Some(schema) = req.schema {
        let s = serde_json::to_string_pretty(schema).unwrap_or_default();
        prompt.push_str("\n\n");
        prompt.push_str(&JSON_ONLY.render(&[("schema", &s)]));
    }
    prompt
}

struct Parsed {
    text: String,
    tools: Vec<String>,
    mcp_servers: Vec<McpServer>,
    /// The CLI reported a failure (Claude `is_error`, Codex `error`/`turn.failed`).
    error: Option<String>,
}

/// Claude Code's stream-json: the `system`/`init` event lists the tools, the `result` event carries the answer.
fn parse_claude(stdout: &str) -> Parsed {
    let mut p = Parsed {
        text: String::new(),
        tools: Vec::new(),
        mcp_servers: Vec::new(),
        error: None,
    };
    for line in stdout.lines() {
        let Ok(ev) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        match ev["type"].as_str() {
            Some("system") if ev["subtype"] == "init" => {
                p.tools = ev["tools"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|t| t.as_str().map(String::from))
                            .collect()
                    })
                    .unwrap_or_default();
                p.mcp_servers = ev["mcp_servers"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|m| {
                                Some(McpServer {
                                    name: m["name"].as_str()?.to_string(),
                                    status: m["status"].as_str().unwrap_or_default().to_string(),
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
            }
            Some("result") => {
                let text = ev["result"].as_str().unwrap_or_default().to_string();
                if ev["is_error"].as_bool() == Some(true) {
                    p.error = Some(if text.is_empty() {
                        ev["subtype"].as_str().unwrap_or("error").to_string()
                    } else {
                        text
                    });
                } else {
                    p.text = text;
                }
            }
            _ => {}
        }
    }
    p
}

/// Codex's answer: the `--output-last-message` file, else the last agent message in its JSONL events.
fn parse_codex(stdout: &str, last_message: &str) -> Parsed {
    let mut text = last_message.trim().to_string();
    let mut error = None;
    let mut from_events = String::new();
    for line in stdout.lines() {
        let Ok(ev) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        // Current format: {"type":"item.completed","item":{"type":"agent_message","text":...}};
        // older: {"msg":{"type":"agent_message","message":...}}.
        if ev["type"] == "item.completed" && ev["item"]["type"] == "agent_message" {
            from_events = ev["item"]["text"].as_str().unwrap_or_default().to_string();
        } else if ev["msg"]["type"] == "agent_message" {
            from_events = ev["msg"]["message"]
                .as_str()
                .unwrap_or_default()
                .to_string();
        } else if ev["type"] == "error" || ev["msg"]["type"] == "error" {
            error = ev["message"]
                .as_str()
                .or(ev["msg"]["message"].as_str())
                .map(String::from);
        } else if ev["type"] == "turn.failed" {
            error = ev["error"]["message"].as_str().map(String::from);
        }
    }
    if text.is_empty() {
        text = from_events;
    }
    // A run that answered is a success even if an earlier event reported a recoverable error.
    if !text.is_empty() {
        error = None;
    }
    Parsed {
        text,
        tools: Vec::new(),
        mcp_servers: Vec::new(),
        error,
    }
}

/// The answer as JSON: the whole text, or the part inside a Markdown fence, or from the first `{`/`[` to the
/// last matching bracket.
pub fn extract_json(text: &str) -> std::result::Result<Value, String> {
    let t = text.trim();
    if t.is_empty() {
        return Err("the answer was empty".into());
    }
    if let Ok(v) = serde_json::from_str(t) {
        return Ok(v);
    }
    if let Some(start) = t.find("```") {
        let body = &t[start + 3..];
        let body = body.strip_prefix("json").unwrap_or(body);
        if let Some(end) = body.find("```")
            && let Ok(v) = serde_json::from_str(body[..end].trim())
        {
            return Ok(v);
        }
    }
    // From each `{` or `[` in order, the first complete JSON value (trailing prose is ignored).
    for (i, c) in t.char_indices() {
        if (c == '{' || c == '[')
            && let Some(Ok(v)) = serde_json::Deserializer::from_str(&t[i..])
                .into_iter::<Value>()
                .next()
        {
            return Ok(v);
        }
    }
    Err("the answer was not a JSON document".into())
}

/// Extracts and validates; the error names what's wrong, for the retry prompt.
pub(crate) fn check(text: &str, schema: &Value) -> std::result::Result<Value, String> {
    let value = extract_json(text)?;
    let validator = jsonschema::validator_for(schema)
        .map_err(|e| format!("HelloFork's schema is invalid: {e}"))?;
    let errors: Vec<String> = validator
        .iter_errors(&value)
        .take(5)
        .map(|e| {
            let at = e.instance_path().to_string();
            if at.is_empty() {
                e.to_string()
            } else {
                format!("{e} (at {at})")
            }
        })
        .collect();
    if errors.is_empty() {
        Ok(value)
    } else {
        Err(format!(
            "it doesn't match the JSON Schema: {}",
            errors.join("; ")
        ))
    }
}

/// What the three CLIs print when they aren't signed in. Tight on purpose: a signed-in Gemini prints "Loaded
/// cached credentials." on every run, so generic words must not count when read from stderr.
const SIGNED_OUT: &[&str] = &[
    "/login",
    "not logged in",
    "please log in",
    "please login",
    "not authenticated",
    "not signed in",
    "invalid api key",
    "auth method",
    "codex login",
    "unauthorized",
];

/// Broader words, trusted only in the CLI's own error message (Claude's `is_error` result, Codex's error event).
const SIGNED_OUT_IN_ERROR: &[&str] = &[
    "log in",
    "login",
    "sign in",
    "api key",
    "authenticat",
    "oauth",
];

pub(crate) fn looks_signed_out(detail: &str, from_cli_error: bool) -> bool {
    let d = detail.to_lowercase();
    SIGNED_OUT.iter().any(|w| d.contains(w))
        || (from_cli_error && SIGNED_OUT_IN_ERROR.iter().any(|w| d.contains(w)))
}

/// `error`: the CLI's own error message (may be empty); `stderr`: everything else it printed.
fn classify(kind: AgentKind, error: &str, stderr: &str) -> CoreError {
    let label = spec(kind).label;
    if looks_signed_out(error, true) || looks_signed_out(stderr, false) {
        CoreError::new(
            ErrorCode::AgentNotSignedIn,
            format!("{label} isn't signed in. Sign in, then check again."),
        )
    } else {
        let detail = if error.trim().is_empty() {
            stderr
        } else {
            error
        };
        failed(kind, &truncate(detail.trim(), 400))
    }
}

fn failed(kind: AgentKind, why: &str) -> CoreError {
    let why = if why.is_empty() {
        "it stopped without an answer"
    } else {
        why
    };
    CoreError::new(
        ErrorCode::AgentFailed,
        format!("{} couldn't do it: {why}", spec(kind).label),
    )
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &s[..end])
}

/// Removes the file when dropped, on every path out of a run.
struct TempFile(PathBuf);

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Ends the run when dropped, on every path out of it: the watchdog first (so it can't fire on a reused group
/// id), then the whole process group (Unix; on Windows `kill_on_drop` ends the CLI itself), then the run's record.
struct RunGuard {
    pid: Option<u32>,
    watchdog: Option<tokio::process::Child>,
    /// Where the run is recorded, and its start time.
    runs: Option<(Store, u64)>,
}

impl Drop for RunGuard {
    fn drop(&mut self) {
        if let Some(w) = self.watchdog.as_mut() {
            // SIGKILL before its stdin closes: the watchdog never sees the end of its pipe and kills nothing.
            let _ = w.start_kill();
        }
        if let Some(pid) = self.pid {
            crate::jobs::kill_group(pid);
        }
        if let (Some((store, started)), Some(pid)) = (self.runs.take(), self.pid)
            && let Ok(rt) = tokio::runtime::Handle::try_current()
        {
            rt.spawn(async move {
                let _ = crate::jobs::forget_agent_run(&store, pid, started).await;
            });
        }
    }
}

/// What the watchdog runs: it waits on its stdin, a pipe only HelloFork holds open. HelloFork kills the watchdog
/// when a run ends; if HelloFork dies first, the pipe closes, `read` fails and the run's group gets SIGKILL.
#[cfg(unix)]
const WATCHDOG: &str = r#"read -r _ || kill -s KILL -- "-$1""#;

/// Starts the watchdog of the run whose process group is `pgid`, in a group of its own (a Ctrl-C to HelloFork's
/// group doesn't take it down with HelloFork). `None` when it can't start: the run goes on without it.
#[cfg(unix)]
fn start_watchdog(pgid: u32) -> Option<tokio::process::Child> {
    let mut cmd = Command::new("/bin/sh");
    cmd.args(["-c", WATCHDOG, "hellofork-watchdog", &pgid.to_string()])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .process_group(0);
    cmd.spawn().ok()
}

fn read_all<R: tokio::io::AsyncRead + Unpin + Send + 'static>(
    pipe: Option<R>,
) -> tokio::task::JoinHandle<String> {
    tokio::spawn(async move {
        let mut buf = Vec::new();
        if let Some(mut p) = pipe {
            let _ = p.read_to_end(&mut buf).await;
        }
        String::from_utf8_lossy(&buf).to_string()
    })
}

fn unique() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    format!(
        "{}-{}-{nanos}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn extracts_json_from_prose_and_fences() {
        assert_eq!(extract_json(r#"{"a":1}"#).unwrap(), json!({"a":1}));
        assert_eq!(
            extract_json("Here:\n```json\n{\"a\":1}\n```\nDone").unwrap(),
            json!({"a":1})
        );
        assert_eq!(
            extract_json("Sure! {\"a\":{\"b\":2}} hope that helps").unwrap(),
            json!({"a":{"b":2}})
        );
        assert_eq!(
            extract_json("Here you go: [{\"id\":\"x\"}] enjoy").unwrap(),
            json!([{"id":"x"}])
        );
        assert!(extract_json("no json").is_err());
        assert!(extract_json("").is_err());
    }

    #[test]
    fn validation_names_the_problem() {
        let schema =
            json!({"type":"object","required":["name"],"properties":{"name":{"type":"string"}}});
        assert!(check(r#"{"name":"x"}"#, &schema).is_ok());
        let e = check(r#"{"nom":"x"}"#, &schema).unwrap_err();
        assert!(e.contains("name"), "{e}");
        let e = check(r#"{"name":3}"#, &schema).unwrap_err();
        assert!(e.contains("/name"), "{e}");
    }

    #[test]
    fn claude_stream_json() {
        let out = r#"{"type":"system","subtype":"init","tools":["Read","mcp__claude_ai_Instacart__cart"],"mcp_servers":[{"name":"claude.ai Instacart","status":"connected"}]}
{"type":"assistant","message":{}}
{"type":"result","subtype":"success","is_error":false,"result":"ok"}"#;
        let p = parse_claude(out);
        assert_eq!(p.text, "ok");
        assert_eq!(p.tools.len(), 2);
        assert_eq!(p.mcp_servers[0].status, "connected");
        assert!(p.error.is_none());
        let p = parse_claude(
            r#"{"type":"result","subtype":"success","is_error":true,"result":"Invalid API key · Please run /login"}"#,
        );
        assert!(looks_signed_out(p.error.as_deref().unwrap(), true));
        assert!(!looks_signed_out("Loaded cached credentials.", false));
    }

    #[test]
    fn codex_events() {
        let out = r#"{"type":"thread.started"}
{"type":"item.completed","item":{"type":"agent_message","text":"{\"a\":1}"}}"#;
        assert_eq!(parse_codex(out, "").text, r#"{"a":1}"#);
        assert_eq!(parse_codex(out, "from file").text, "from file");
        let p = parse_codex(r#"{"type":"error","message":"401 Unauthorized"}"#, "");
        assert!(p.error.is_some());
    }

    #[test]
    fn args_per_agent() {
        let files = [
            PathBuf::from("/tmp/v/frame1.jpg"),
            PathBuf::from("/tmp/v/caption.txt"),
        ];
        let req = RunRequest {
            prompt: "x",
            schema: None,
            files: &files,
            allowed_tools: &["mcp__claude_ai_Instacart__retailers"],
        };
        let last = PathBuf::from("/tmp/last.txt");
        let c = agent_args(AgentKind::Claude, &req, &last);
        assert_eq!(
            &c[..4],
            ["-p", "--output-format", "stream-json", "--verbose"]
        );
        assert!(c.contains(&"mcp__claude_ai_Instacart__retailers".to_string()));
        assert!(c.contains(&"--disallowedTools".to_string()));
        assert_eq!(c.iter().filter(|a| *a == "--add-dir").count(), 1);
        let x = agent_args(AgentKind::Codex, &req, &last);
        assert_eq!(x[0], "exec");
        assert_eq!(x[1], "--image=/tmp/v/frame1.jpg");
        assert_eq!(x.last().unwrap(), "-");
        let g = agent_args(AgentKind::Gemini, &req, &last);
        assert_eq!(g[0], "-p");
        assert!(g.contains(&"/tmp/v".to_string()));
    }

    #[test]
    fn claude_runs_are_held_to_their_tools() {
        let flag = |a: &[String], f: &str| a[a.iter().position(|x| x == f).unwrap() + 1].clone();
        // An Order run: the cart tool alone, no built-in tool but ToolSearch, the other Instacart tools denied.
        let a = claude_tool_args(&["mcp__claude_ai_Instacart__cart"]);
        assert_eq!(flag(&a, "--tools"), "ToolSearch");
        assert_eq!(flag(&a, "--allowedTools"), "mcp__claude_ai_Instacart__cart");
        assert_eq!(
            flag(&a, "--disallowedTools"),
            "mcp__claude_ai_Instacart__retailers,mcp__claude_ai_Instacart__search_products"
        );
        // The Store list: never the cart tool.
        let a = claude_tool_args(&["mcp__claude_ai_Instacart__retailers"]);
        assert!(flag(&a, "--disallowedTools").contains("mcp__claude_ai_Instacart__cart"));
        // Built-in tools pass through `--tools`; no Instacart tool named, all three denied.
        let a = claude_tool_args(&["Read"]);
        assert_eq!(flag(&a, "--tools"), "Read");
        // A permission rule keeps its path in `--allowedTools`; `--tools` gets the bare name, once.
        let a = claude_tool_args(&["Read(//data/videos/j1/frames/**)", "Read"]);
        assert_eq!(flag(&a, "--tools"), "Read");
        assert_eq!(
            flag(&a, "--allowedTools"),
            "Read(//data/videos/j1/frames/**),Read"
        );
        assert_eq!(flag(&a, "--disallowedTools").split(',').count(), 3);
        // No MCP tool allowed: no MCP server loaded either. An Instacart run keeps its connector.
        assert!(a.iter().any(|x| x == "--strict-mcp-config"));
        assert!(
            !claude_tool_args(&["mcp__claude_ai_Instacart__retailers"])
                .iter()
                .any(|x| x == "--strict-mcp-config")
        );
        // No tool at all: no built-in tool, nothing pre-approved, every Instacart tool denied.
        let a = claude_tool_args(NO_TOOLS);
        assert_eq!(flag(&a, "--tools"), "");
        assert!(!a.iter().any(|x| x == "--allowedTools"));
        assert_eq!(flag(&a, "--disallowedTools").split(',').count(), 3);
        assert!(a.iter().any(|x| x == "--strict-mcp-config"));
        // No list: the person's Claude Code as it is.
        assert!(claude_tool_args(&[]).is_empty());
        let req = RunRequest::new("x");
        let c = agent_args(AgentKind::Claude, &req, Path::new("/tmp/l"));
        assert!(
            !c.iter()
                .any(|a| a.starts_with("--tools") || a.contains("allowedTools"))
        );
    }

    #[test]
    fn prompt_carries_files_and_schema() {
        let files = [PathBuf::from("/tmp/v/frame1.jpg")];
        let schema = json!({"type":"object"});
        let req = RunRequest {
            prompt: "Write it.",
            schema: Some(&schema),
            files: &files,
            allowed_tools: &[],
        };
        let p = full_prompt(&req);
        assert!(p.starts_with("Write it."));
        assert!(p.contains("- /tmp/v/frame1.jpg"));
        assert!(p.contains("\"type\": \"object\""));
    }
}
