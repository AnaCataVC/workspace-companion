# AGENTS.md — AI Agent Guidelines & Architecture Manual

This document serves as the operational manual, architecture reference, and workflow guide for AI coding agents operating within the **Worktree & Workspace Companion** repository.

---

## 1. Project Overview & Architecture

**Worktree & Workspace Companion** is an ultra-lightweight, native Windows system tray utility and Spotlight-style floating dashboard built with **Tauri v2**, **Rust**, **Svelte 5**, and **Tailwind CSS**. It streamlines developer workflows by managing Git Worktrees and multi-account GitHub CLI setups.

### Core Architecture:
- **`src-tauri/` (Rust Backend)**:
  - System tray initialization, Spotlight floating window positioning, and WebView2 background memory suspension (`tauri::tray::TrayIconBuilder`, `tauri-plugin-positioner`, `tray.rs`, `tauri.conf.json`). `tray.rs` owns `PanelState` (pinned/busy flags), `toggle_main_window` (shared by the tray click and the global **Alt+Space** shortcut via `tauri-plugin-global-shortcut`), and WebView2 `TrySuspend` / `Resume` lifecycle hooks.
  - Safe subprocess execution with `CREATE_NO_WINDOW = 0x08000000` to prevent console flashing on Windows, paired with unified single-pass `git for-each-ref` queries, direct `.git/` ref inspection, and local `%APPDATA%\GitHub CLI\hosts.yml` parsing (`< 1 ms`).
  - Modular services layer in `src-tauri/src/services/` (`git.rs`, `gh.rs`, `worktree_cleaner.rs`, `branch_cleaner.rs`, `config.rs`, `quick_actions.rs`).
  - Tauri IPC command handlers in `src-tauri/src/commands/` (`worktrees.rs`, `branches.rs`, `gh_auth.rs`, `quick_actions.rs`, `panel.rs` for `set_panel_state` / `hide_panel`).
  - Scan events: `scan_worktrees(scanId)` streams `repo-scanned`, `repo-scan-failed` and `scan-complete`, each carrying the `scanId`; the frontend batches incoming `repo-scanned` events via `requestAnimationFrame`, ignores events from a superseded scan, and keeps the previous list until `scan-complete`.
- **`src/` (Svelte 5 & TypeScript Frontend)**:
  - `App.svelte`: Root floating panel, active views, `requestAnimationFrame` scan batching, and global shortcuts.
  - `lib/components/`: Modular Svelte 5 components (`WorktreeList`, `WorktreeCard`, `NewWorktreeModal`, `BranchSwitcherModal`, `RemoveWorktreeModal`, `QuickActionsModal`, `WatchFoldersModal`, `GhAccountModal`, `Header`, `AccountFilterBar`, `BranchBatchDeleteModal`).
  - `lib/stores/`: Reactive store modules (`worktrees.ts`, `ghAuth.ts`, `appConfig.ts`, `editors.ts`, `batchSelection.ts`, `branchCleaner.ts`, `quickActions.ts`).
  - `lib/actions/`: Svelte actions shared by every modal (`closeOnEscape.ts`, `autofocus.ts` for initial focus + focus trap + focus restore).
  - `lib/utils/`: Pure helpers (`errors.ts`, `paths.ts` for separator-boundary path matching, `protectionReason.ts`).
  - `lib/types.ts`: TypeScript contracts and data structures.
  - Modern pastel theming and Tailwind CSS styling.
- **`releases/`**: Local staging output for the standalone Windows NSIS installer (`Workspace-Companion-v<version>-Setup.exe`, gitignored).

---

## 2. Directory Structure

```text
workspace-companion/
├── src/                           # Svelte 5 frontend application
│   ├── lib/                       # Svelte components, stores, & utilities
│   │   ├── components/            # UI components (cards, modals, header, filters)
│   │   ├── stores/                # Reactive state management stores
│   │   └── types.ts               # Shared TypeScript interfaces & types
│   ├── app.css                    # Tailwind CSS directives and custom scrollbars
│   ├── App.svelte                 # Root application component
│   └── main.ts                    # Frontend entrypoint
├── src-tauri/                     # Rust backend & Tauri configuration
│   ├── src/                       # Rust source code
│   │   ├── commands/              # Tauri IPC command invocations
│   │   ├── services/              # Git engine, GitHub CLI, cleaner, and config services
│   │   ├── tray.rs                # System tray, window visibility & WebView2 suspension
│   │   ├── lib.rs                 # Tauri plugin builder and setup logic
│   │   └── main.rs                # Rust binary entrypoint
│   ├── Cargo.toml                 # Rust dependencies & release LTO profile
│   ├── tauri.conf.json            # Tauri v2 window & WebView2 browser flags
│   └── capabilities/              # Tauri v2 security capabilities
├── docs/                          # Project documentation, ADRs, benchmarks & references
│   └── external-references/       # Topic-specific research & technical references
├── public/                        # Static assets, logos, and tray icons
├── releases/                      # Compiled desktop installers (gitignored)
├── package.json                   # Frontend dependencies and npm scripts
└── README.md                      # Bilingual project documentation (EN / README.es.md)
```

---

## 3. Mandatory Agent Rules & Directives

### Language & Communication
- **Source Code**: All Rust and TypeScript code (types, functions, variables, comments) MUST be in **English**.
- **User Chat**: Communicate with the user in **Spanish** unless requested otherwise.
- **Git Commits**: Use **Conventional Commits** in **English** (e.g., `feat: ...`, `fix: ...`, `docs: ...`, `refactor: ...`).
- **README**: Maintain symmetric bilingual documentation (`README.md` in English and `README.es.md` in Spanish) with zero country flag emojis.

### Security & Privacy
- **Absolute Paths**: NEVER leak absolute user paths into code, documentation, or commit messages. Always use relative paths, standard environment variables (e.g., `%LOCALAPPDATA%`), or generic placeholders.
- **Git Guardrails**: Before automating or calling `git worktree remove`, ALWAYS execute pre-flight dirty checks (`git status --porcelain`) to avoid deleting uncommitted changes.

### PowerShell Environment
- **Command Chaining**: NEVER use `&&` or `||` in terminal commands. Use `;` or separate sequential commands.
- **GitHub CLI Context**: Switch to personal account `AnaCataVC` (`gh auth switch -u AnaCataVC --hostname github.com 2>$null`).

---

## 4. Development & Build Commands (PowerShell)

### Development Mode
```powershell
# Install frontend dependencies
npm install

# Run application in desktop development mode (Hot Module Reloading)
npx tauri dev
```

### Type Checking & Build
```powershell
# Run Svelte and TypeScript type check
npm run check

# Run Rust backend tests
cd src-tauri; cargo test; cd ..

# Build production frontend
npm run build

# Build complete Tauri desktop installer and standalone release
npx tauri build
```

---

## 5. Architectural Standards & Best Practices

1. **Subprocess Ergonomics**: Any subprocess spawned from Rust (`std::process::Command`) to run `git` or `gh` must use Windows creation flag `0x08000000` (`CREATE_NO_WINDOW`) and `Stdio::null()` to eliminate console pop-ups and prevent lingering I/O handles.
2. **Git Porcelain & Unified Ref Parsing**: Parse machine-readable porcelain formats (`git worktree list --porcelain`, `git status --porcelain=v1 --no-ahead-behind`) for working-tree state, and consolidate repository branch/orphan/commit metadata into a single `git for-each-ref` call paired with direct `.git/` ref inspection.
3. **Tray, Window & WebView2 Memory Lifecycle**: The window toggles on a single tray click (never on `DoubleClick`, which also delivers two clicks) and on `Alt+Space`. `CloseRequested` and top-level `Escape` hide the window to the tray via `hide_main_window` instead of quitting. When hidden (and not `busy`), `tray.rs` calls `SetIsVisible(false)`, sets `COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW`, and invokes `ICoreWebView2_3::TrySuspend`; `show_main_window` invokes `Resume()` and restores normal memory target level. The window does not disappear when moved or when focus changes; the pin toggle controls `Always on Top` (`set_always_on_top`).
4. **Config Schema Evolution & Backward Compatibility**: Always annotate new fields in `AppConfig` with `#[serde(default = "...")]` in Rust and provide fallback defaults via nullish coalescing (`??`) in TypeScript. This prevents deserialization failures on existing `app_config.json` files.
5. **Launcher Disambiguation & Subprocess Safety**: Always distinguish between GUI code editors (`open_in_editor`) and interactive CLI/terminal environments (`open_in_terminal`). Escape literal paths when interpolating into shell commands (e.g. `path.replace('\'', "''")` for PowerShell).
6. **Direct GUI IDE Binary Resolution**: GUI code editors (VS Code, Cursor, Windsurf, Antigravity IDE) must be resolved directly to their native Win32 `.exe` via `resolve_gui_binary` (inspecting `%LOCALAPPDATA%`, `%ProgramFiles%`, Insiders, and in-process `std::env::split_paths` `PATH` parent un-nesting without spawning `where.exe`), cached in `OnceLock`, and spawned without shell wrappers to guarantee instant, zero-console execution.
7. **Release Packaging & Distribution (Single Deliverable Policy - Setup EXE Only)**: For all releases, publishing is automated via `.github/workflows/release.yml` upon pushing a semantic version tag (`git tag vX.Y.Z && git push origin vX.Y.Z`). The workflow runs Svelte checks, Vite build, Cargo tests, generates the official Windows NSIS Setup installer (`Workspace-Companion-vX.Y.Z-Setup.exe`), and publishes the GitHub Release (GitHub natively computes and displays the SHA-256 digest on the web UI). The `tauri.conf.json` bundle targets must strictly remain `["nsis"]`. NEVER generate, upload, or distribute standalone portable executables (`.exe`), unpackaged binaries, `.msi` installers, compressed archives (`.zip`), or auxiliary checksum files (`.sha256`) as GitHub Release assets.
8. **Atomic Bulk Operations & Rayon Concurrency Bounds**: High-impact or multi-step operations (such as Quick Actions and bulk cleanups) must execute server-side in Rust. Concurrency is strictly bounded via `GitService::repo_pool()` (`wc-git-*`, capped to `2..=6` worker threads): parallel processing (`par_iter`) is permitted ONLY across distinct repositories, while operations within any single repository (including `scan_repository` worktree enrichment) must remain strictly sequential to eliminate `.git/index` lock contention and Windows Defender process storms. Furthermore, destructive cleanups must never invoke `git clean` with `-x` or `-X` (preserving `.env` and `.gitignore` files), default branches must always remain protected, and any `for-each-ref` error must propagate fail-closed (`branch_query_error`) so `remove_branches_batch` refuses unverifiable repositories. When deleting local branches in batch, note that Git's unforced `git branch -d` evaluates reachability against `HEAD` rather than the default branch; if `HEAD` has diverged, verified `is_merged` branches safely fall back to `-D`.
9. **Multi-Density Parity & Keyboard-First Ergonomics**:
   - **Shared Micro-Components**: For UI capabilities shared between distinct view densities (e.g. Compact list rows vs. Detailed cards), extract self-contained micro-components (e.g. `EditorSplitButton`, `CopyPathButton`) rather than duplicating template markup, menu state, or keyboard listeners.
   - **Single-Source Navigation Stores**: Arrow-key navigation (`↑`/`↓`/`Enter`) and rendered item lists MUST share a single derived store (e.g. `navigableWorktrees`) reflecting active filters, queries, and collapsed states to prevent selection drift.
   - **Non-Blocking Additive Selections**: Repository-scoped batch triggers (such as cleaning orphaned worktrees) must merge additively into the active selection store (`selectRepo`) rather than prompting with browser-native blocking dialogs (`window.confirm`) or discarding existing multi-repo selections.
10. **Windows Long Paths & Resilient Filesystem Deletions**:
    - **Git Subprocess Invariant**: All Git subprocesses spawned on Windows via `GitService::build_command` MUST automatically inject global argument `-c core.longpaths=true`. This eliminates `Filename too long` (`ENAMETOOLONG`) errors on deep repository trees (e.g. `node_modules` in pnpm/npm).
    - **Resilient Recursive Cleanup**: Destructive directory removal of leftover or unlinked worktrees must use `WorktreeCleanerService::force_remove_directory`, which normalizes paths with Windows verbatim syntax (`\\?\` for up to 32,767 characters), strips `FILE_ATTRIBUTE_READONLY` flags prior to deletion to prevent `os error 5 (AccessDenied)`, and unlinks symlinks/junctions safely without recursing into target directories.
