# Going public: CI and runner checks

The full go-public checklist is issue #44. This page covers the CI side (#174).

## Before switching visibility

1. Settings → Actions → General → "Approval for running fork pull request workflows from contributors": set
   "Require approval for all outside collaborators".
2. Remove the self-hosted runner from this repository (Settings → Actions → Runners → remove), and stop its
   `gh-runner-*` container on the home server. On a public repository a fork's pull request runs the workflow files from its
   own branch, so it can set `runs-on` back to `[self-hosted]`; only an unregistered runner keeps the home server out.
   No job needs it once public: the `release.yml` build jobs are already GitHub-hosted, and every other job switches
   to hosted by itself (below).

## What changes by itself

The workflows pick their runner from the repository's visibility, so nothing has to be edited on the day it goes
public:

- `ci.yml` (`web`, `core`) and `release.yml` (`draft`, `publish`) run on the self-hosted runner while the
  repository is private, and on GitHub-hosted `ubuntu-latest` once it is public. This moves this repository's own
  jobs off the home server; it does not stop a fork's edited workflow from asking for the home server, which is why the runner is
  removed first.
- The `desktop` job in `ci.yml` compiles the Tauri app (`cargo clippy` and `cargo test` for `hellofork-desktop`). It
  is skipped while the repository is private, so it has never run before going public.

## After going public

1. Check the first run of the `desktop` job (Actions → CI, on the first push or pull request after the switch). It is
   the first time the desktop crate is compiled in CI: fix what it finds before tagging a release.
2. Check that `web` and `core` ran on a GitHub-hosted runner, and that Settings → Actions → Runners lists no
   self-hosted runner.
