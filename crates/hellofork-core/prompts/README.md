# Prompts

Every prompt HelloFork sends to the person's Agent, as plain text files, one per prompt and version:
`<name>.v<N>.txt`. Change a prompt by adding the next version and pointing `src/agent/prompts.rs` at it, so a
run can always say which prompt it used. `{{name}}` marks a value the core fills in (`Prompt::render`).

| File | Used by | What it asks |
|---|---|---|
| `signed_in_check.v1.txt` | `agent.detect`, Claude's reach check | Say ok (proves the CLI runs signed in; Claude's init event lists its tools) |
| `json_only.v1.txt` | every run with a schema | Answer with one JSON document matching the schema |
| `files.v1.txt` | runs with files | The files to read for this task |
| `json_retry.v1.txt` | the one retry | The validation error and the previous answer, answer again |
| `instacart_reach.v1.txt` | `agent.checkInstacart` (Codex, Gemini) | List a few Instacart retailers with your Instacart tool, or say you have none |
| `instacart_retailers.v1.txt` | `agent.listStores` | Instacart retailers delivering to a ZIP code |

Other tickets add theirs next to these (Menu cards, full Recipe, swap, Video import, Order, Store list).
