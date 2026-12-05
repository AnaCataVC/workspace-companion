# ADR 0008: Unified Git Ref Queries, Local GitHub CLI Config Parsing, and WebView2 Memory Suspension

## Status
Accepted (Amends ADR 0001 and ADR 0005)

## Context
As watched repository counts and worktree densities grew, two operational bottlenecks emerged on Windows:

1. **Subprocess & Network Latency During Scans and Actions**:
   - Spawning `git.exe` via `CreateProcessW` on Windows incurs ~40–80 ms of fixed OS and Windows Defender (`MsMpEng.exe`) filter-driver overhead per process before Git performs any work.
   - Even after ADR 0005 hoisted repo-wide checks out of the per-worktree loop, `scan_repository` still spawned `5 + W` subprocesses per repository (`worktree list --porcelain`, `symbolic-ref`, `branch -vv`, `branch --merged`, `show -s`, `branch --list`, plus `status --porcelain` per worktree) and used nested Rayon iterators (`discovered.par_iter()` wrapping intra-repo `worktrees.par_iter_mut()`), unleashing 150+ simultaneous `git.exe` processes across multi-repo workspaces.
   - Startup IDE probing shelled out to `where.exe` repeatedly for uninstalled editors.
   - `GhService::get_accounts` invoked `gh auth status`, which performs live HTTPS validation roundtrips to `api.github.com` (~800–2,500 ms) on startup, account switches, and `SyncDefaultBranch` runs.
   - Switching to the **Branches** tab triggered a full `scan_branches_for_cleanup` IPC pass despite `scan_repository` already computing and maintaining `localBranches` in memory.

2. **Idle Background Memory Footprint in System Tray**:
   - Calling `window.hide()` hides only the Win32 parent `HWND` while leaving all `msedgewebview2.exe` subprocesses (Browser, GPU compositor, Renderer, Utility) active in memory (~110–170 MB RAM while idle in the tray).

3. **Platform Evaluation (Tauri v2 + Rust vs. .NET WPF)**:
   - Migrating to `.NET WPF` was evaluated to reduce idle RAM and improve task execution speed.
   - Analysis confirmed that migrating to WPF would **not** improve task speed because execution time was dominated by Win32 `git.exe`/`gh.exe` process creation and `gh auth status` network I/O rather than language or UI runtime overhead. Meanwhile, WPF lacks `NativeAOT` and full trimming (~55–75 MB self-contained installer vs. ~4–6 MB NSIS installer), lacks built-in system tray and global hotkey APIs, and forfeits cross-platform portability.

## Decision

1. **Retain Tauri v2 + Rust + Svelte 5 and Optimize the Native Execution Pipeline**:
   - Keep the existing stack and eliminate subprocess, network, and idle WebView2 overhead directly in `src-tauri/` and `src/`.

2. **Hybrid Git Read Fast-Path (Direct `.git/` Inspection + Single `git for-each-ref`)**:
   - Honor the safety invariants established in [Adversarial Stress-Test: Native Git Crates](../external-references/git-native-library-migration-stress-test.md): retain `git worktree list --porcelain` and `git status --porcelain=v1 --no-ahead-behind` so Git's own index lock handling, `core.autocrlf`, and LFS smudge filters remain the single source of truth for working-tree dirtiness.
   - Resolve the shared `.git` directory (`resolve_common_git_dir`, handling root `.git/`, linked worktree `.git` pointer + `commondir`, and bare repos) and default branch (`refs/remotes/origin/HEAD`, `refs/heads/main`, `refs/heads/master`, `packed-refs`) directly in Rust with zero subprocesses, falling back to Git CLI if `reftable` is detected.
   - Collapse `branch -vv`, `branch --merged`, `branch --list`, and branch-tip `show -s` into **one `git for-each-ref` call** delimited by `%1f` (`\x1f`) using `%(upstream:track)` and `%(ahead-behind:refs/heads/<default>)` (with automatic fallback for Git < 2.41).
   - **Fail-Closed Corrupt-Ref Invariant**: Record any `for-each-ref` failure in `RepoOrphanContext::branch_query_error` and propagate `Err` from `list_local_branches_with_context` so `BranchCleanerService::remove_branches_batch` continues to refuse deletions if repository ref state cannot be verified (preserving ADR 0006).

3. **Bounded Inter-Repository Worker Pool & Strictly Sequential Intra-Repo Execution**:
   - Replace unbounded global/nested Rayon parallelism with `GitService::repo_pool()` (`wc-git-*`, bounded to `2..=6` worker threads) across repository discovery, scanning, branch cleanup, and Quick Actions.
   - Keep per-worktree enrichment within each repository strictly sequential (`worktrees.iter_mut()`) to prevent `.git/index` lock contention and Windows Defender process-creation storms.

4. **In-Process `PATH` Probing & Local `hosts.yml` GitHub CLI Discovery**:
   - Replace `where.exe` calls in `GitService` with direct `std::env::split_paths` filesystem checks and cache `detect_installed_editors()` via `OnceLock`.
   - Parse `%APPDATA%\GitHub CLI\hosts.yml` (or `GH_CONFIG_DIR/hosts.yml`) directly in `GhService::get_accounts()` (`< 1 ms`, zero network I/O), extracting strictly hostnames, `users` keys, and the active `user` key while ignoring all token/credential fields, falling back to `gh auth status` only when no local config exists.

5. **Frontend `requestAnimationFrame` Scan Batching & Instant View Switching**:
   - Batch streaming `repo-scanned` IPC events per animation frame in `App.svelte` to avoid repeated store clones and derived-filter recomputations.
   - Populate the **Branches** view immediately (`0 ms`) from synchronized `repo.localBranches` state, reserving `scan_branches_for_cleanup` for explicit manual refresh.

6. **WebView2 Tray Memory Suspension & Release LTO**:
   - When hiding the panel to the system tray (`hide_main_window`), explicitly call `ICoreWebView2Controller::SetIsVisible(false)` followed by `ICoreWebView2_19::SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW)` and `ICoreWebView2_3::TrySuspend` (skipped only while a background action is actively marked `busy`). Note: `SetIsVisible(false)` is a strict prerequisite on Windows; calling `TrySuspend` while the controller remains marked visible fails with `ERROR_INVALID_STATE`.
   - On `show_main_window` (tray click or `Alt+Space`), call `Resume()`, restore `COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL`, and set `SetIsVisible(true)`.
   - Configure window-scoped `additionalBrowserArgs` (`--renderer-process-limit=1` merged with `wry`'s default `--disable-features` switches) in `tauri.conf.json` so child terminals/IDEs never inherit WebView2 environment overrides, and enable `lto = true`, `codegen-units = 1`, `strip = true`, and `panic = "abort"` under `[profile.release]`.

## Consequences
- **Positive**:
  - Per-repository context subprocesses drop from `3–5` down to **`1`**, achieving a **15x–30x subprocess reduction** and up to **32x faster context evaluation** on multi-worktree repositories ([see updated benchmark](../benchmarks/context-caching-benchmark.md)).
  - GitHub CLI account discovery and `SyncDefaultBranch` pre/post account checks drop from `~800–2,500 ms` of network latency to `< 1 ms`.
  - Idle system tray RAM drops substantially via WebView2 suspension while keeping instant resume on `Alt+Space` or tray click.
- **Negative**:
  - Direct `.git/` default-branch inspection and `hosts.yml` parsing rely on Git and GitHub CLI file conventions; both paths include automatic fallbacks to `git` / `gh` CLI commands if non-standard layouts (such as `reftable` or missing `hosts.yml`) are encountered.
