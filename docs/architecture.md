# Technical Architecture & Design

This document details the system architecture, component breakdown, concurrency model, and data contracts for **Worktree & Workspace Companion**.

---

## 1. System Overview

**Worktree & Workspace Companion** is a native Windows system tray utility and Spotlight-style floating dashboard built with **Tauri v2**, **Rust**, **Svelte 5**, and **Tailwind CSS**.

```mermaid
graph TD
    User(["User / System Tray"]) -->|"Click Tray Icon / Alt+Space"| Window["Floating Dashboard Window"]
    Window -->|"Svelte 5 UI"| Frontend["Frontend Stores & Components"]
    Frontend -->|"Tauri IPC invoke / events"| Commands["Rust IPC Commands"]
    Commands -->|"Bounded Rayon Pool"| Services["Rust Services Layer"]
    Services -->|"Porcelain & for-each-ref"| GitCLI["Git CLI & Direct .git Reader"]
    Services -->|"Local hosts.yml / switch"| GhCLI["GitHub CLI Engine"]
    Services -->|"Atomic JSON"| ConfigEngine["Config & Watch Folders Engine"]
```

---

## 2. Backend Architecture (`src-tauri/`)

The Rust backend handles low-level OS interactions, system tray and WebView2 memory lifecycle, and bounded subprocess execution.

### Key Subsystems:

1. **System Tray, Global Shortcut & WebView2 Memory Lifecycle (`tray.rs`, `lib.rs`, `tauri.conf.json`)**:
   - Enforces single-instance execution via `tauri-plugin-single-instance` (focusing the existing window on secondary launches).
   - Manages the tray icon using `tauri::tray::TrayIconBuilder` and positions the window adjacent to the tray via `tauri-plugin-positioner`.
   - Toggles visibility on single left-click or global `Alt+Space` (`tauri-plugin-global-shortcut`). `CloseRequested` (`X`) and top-level `Escape` hide the window to the tray instead of quitting; the pin button toggles `Always on Top` (`set_always_on_top`).
   - **WebView2 Memory Suspension (ADR 0008)**: On Windows, hiding the panel invokes `SetIsVisible(false)`, lowers memory target via `COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW`, and calls `ICoreWebView2_3::TrySuspend` (deferring until `busy` clears when a scan or action is running). Reopening calls `Resume()` and restores normal target level. `tauri.conf.json` configures window-scoped `additionalBrowserArgs` (`--renderer-process-limit=1` and disabled background browser features) without polluting spawned child process environments.

2. **Git Engine & Process Service (`services/git.rs`)**:
   - Parses machine-readable output from `git worktree list --porcelain` and `git status --porcelain=v1 --no-ahead-behind`.
   - Resolves shared `.git` directories (`resolve_common_git_dir`, supporting root `.git/`, linked worktree `.git` files + `commondir`, and bare repos) and default branches (`refs/remotes/origin/HEAD`, `refs/heads/main`, `refs/heads/master`, `packed-refs`) directly in Rust with zero subprocesses.
   - Captures all local branch tips, upstream `[gone]` flags, merge reachability (`%(ahead-behind:...)`), and commit metadata in **one unified `git for-each-ref` call** (`%1f` field separator), propagating any corrupt-ref failure fail-closed via `branch_query_error` (ADR 0008).
   - Executes subprocesses with Windows creation flag `CREATE_NO_WINDOW = 0x08000000`, `-c core.longpaths=true`, `GIT_TERMINAL_PROMPT=0`, `GIT_OPTIONAL_LOCKS=0`, and `Stdio::null()`.
   - Provides a shared bounded worker pool `GitService::repo_pool()` (`wc-git-*`, `2..=6` threads) for inter-repository concurrency.
   - Provides decoupled, zero-console launchers:
     - `open_in_editor`: Resolves native Win32 GUI executables directly via `resolve_gui_binary` (`%LOCALAPPDATA%`, `%ProgramFiles%`, Insiders, and in-process `std::env::split_paths` un-nesting without spawning `where.exe`), cached in `OnceLock`.
     - `open_in_terminal`: Dispatches to terminal environments (Windows Terminal `wt`, PowerShell, CMD, Git Bash, AGY CLI) with fallback cascade.
   - `CreateWorktreeResult`/`CheckoutBranchResult` carry a freshly enriched `worktree_info` for delta-patching in the frontend (ADR 0005), and all blocking handlers run inside `tauri::async_runtime::spawn_blocking`.

3. **GitHub CLI Service (`services/gh.rs`)**:
   - Reads authenticated GitHub accounts and active identity directly from local `%APPDATA%\GitHub CLI\hosts.yml` (or `GH_CONFIG_DIR/hosts.yml`) in `< 1 ms` with zero network I/O and zero credential exposure, falling back to `gh auth status` only if local config is absent.
   - Switches active identities via `gh auth switch --hostname github.com -u <user>` concurrently without blocking IDE/terminal launches.

4. **Orphaned Worktree Cleaner (`services/worktree_cleaner.rs`)**:
   - Discovers repositories across watched folders in parallel on `GitService::repo_pool()`.
   - Computes `RepoOrphanContext` once per repository (`build_repo_orphan_context`) and enriches worktrees sequentially within each repository (`worktrees.iter_mut()`) to avoid `.git/index` lock contention and nested thread bursts, querying `git show -s` only when detached-HEAD commits are not already present in the branch-tip snapshot.
   - Enforces pre-flight dirty checks (`git status --porcelain=v1 --no-ahead-behind`) and resilient long-path fallback cleanup (`force_remove_directory` with verbatim `\\?\` paths, readonly flag stripping, and safe symlink unlinking).

5. **Branch Cleaner (`services/branch_cleaner.rs`)**:
   - Evaluates local branches in memory via `GitService::list_local_branches_with_context` during repository scans, and re-verifies status server-side immediately prior to `remove_branches_batch` so default and checked-out branches can never be deleted (ADR 0006).
   - Uses `git branch -d` with safe fallback to `-D` when `HEAD` is off the default branch and `is_merged` was verified against the default branch.

6. **Quick Actions & Bulk Cleanup Service (`services/quick_actions.rs`)**:
   - Implements non-destructive multi-repo synchronization (`SyncDefaultBranch`: `git fetch --all --prune`, dirty/lock pre-flight guards, `git pull --ff-only`, and per-`@account` `gh auth` grouping) alongside bounded destructive cleanup presets (`DiscardUncommitted`, `NukeWorktrees`, `CleanBranches`, `TotalFreshStart`) on `GitService::repo_pool()` (ADR 0007).

7. **Configuration Service (`services/config.rs`)**:
   - Manages user preferences, watched root folders, default editor/terminal, view density, and pin state using atomic `.tmp` swaps and `#[serde(default)]` backward compatibility.

---

## 3. Frontend Architecture (`src/`)

The frontend is built with **Svelte 5** leveraging reactive stores and shared micro-components across Compact and Detailed view densities.

### Directory Structure:
- `src/lib/components/`:
  - `Header.svelte`: Top toolbar with view switcher, 1-click Sync to Main, Quick Actions trigger, GitHub active account badge, search bar, density toggle, and pin control.
  - `AccountFilterBar.svelte` & `BranchFilterBar.svelte`: Account and status filter bars with single-pass tallies and cross-repository "select all filtered" controls.
  - `WorktreeList.svelte`, `WorktreeCard.svelte` & `WorktreeItemRow.svelte`: Hierarchical Compact rows and Detailed cards sharing `EditorSplitButton`, `CopyPathButton`, `DirtyDiffPopover`, and inline unmounted branch drawers.
  - `BranchList.svelte`, `BranchItemRow.svelte`, `BranchCard.svelte` & `BranchStatusBadges.svelte`: Multi-density Branch Cleaner views.
  - Modals: `NewWorktreeModal`, `BranchSwitcherModal`, `RemoveWorktreeModal`, `BatchDeleteModal`, `BranchBatchDeleteModal`, `ReleaseBranchModal`, `QuickActionsModal`, `WatchFoldersModal`, and `GhAccountModal`.
- `src/lib/actions/`:
  - `closeOnEscape.ts` & `autofocus.ts`: Escape containment (`preventDefault` + `stopPropagation`), initial focus, focus trap, and focus restoration.
- `src/lib/utils/`:
  - `ipc.ts`, `errors.ts`, `paths.ts`, and `protectionReason.ts`.
- `src/lib/stores/`:
  - `worktrees.ts`, `branchCleaner.ts`, `batchSelection.ts`, `branchSelection.ts`, `quickActions.ts`, `ghAuth.ts`, `appConfig.ts`, `editors.ts`, `forceDeleteIntent.ts`, and `notifications.ts`.

### State Update & Rendering Strategy
- **Delta Patching**: Single-item mutations (`create`, `delete`, `checkout`, `stash`, `discard`, `release`) patch `scannedRepos` and reconcile `localBranches` in memory without full rescans (ADR 0005).
- **`requestAnimationFrame` Scan Batching**: Streaming `repo-scanned` events are buffered per animation frame in `App.svelte` so multi-repository scans update reactive stores once per frame rather than per repository event (ADR 0008).
- **Zero-Cost View Switching**: Switching to **Branches** populates immediately (`0 ms`) from `repo.localBranches` already maintained in `scannedRepos`, reserving `scan_branches_for_cleanup` for manual refresh.

---

## 4. Security & Safety Principles

1. **Subprocess Isolation**: Background subprocesses run without shell wrappers (`CREATE_NO_WINDOW`) and detached `stdin` (`Stdio::null()`).
2. **Fail-Closed Destructive Guardrails**: Worktree and branch removals re-verify dirty, default, and checked-out invariants server-side immediately before execution; corrupt ref lookups abort batch branch deletions rather than failing open.
3. **Configuration Resilience**: Backward-compatible schema deserialization prevents configuration loss across updates.
4. **Zero Credential & Path Exposure**: Local `hosts.yml` parsing ignores all token fields, and documentation/telemetry never leak local machine paths.
