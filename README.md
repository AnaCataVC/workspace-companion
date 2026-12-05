<p align="center">
  <img src="icon.png" alt="workspace-companion Logo" width="120" />
</p>

# Worktree & Workspace Companion

[English](README.md) | [Español](README.es.md)

[![CI](https://github.com/AnaCataVC/workspace-companion/actions/workflows/ci.yml/badge.svg)](https://github.com/AnaCataVC/workspace-companion/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/Rust-1.97%2B-orange?style=flat&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Tauri v2](https://img.shields.io/badge/Tauri-v2-blue?style=flat&logo=tauri&logoColor=white)](https://v2.tauri.app)
[![Svelte 5](https://img.shields.io/badge/Svelte-v5-ff3e00?style=flat&logo=svelte&logoColor=white)](https://svelte.dev)
[![TailwindCSS](https://img.shields.io/badge/TailwindCSS-v3-38bdf8?style=flat&logo=tailwindcss&logoColor=white)](https://tailwindcss.com)
[![GitHub CLI](https://img.shields.io/badge/GitHub%20CLI-Integrated-2088FF?style=flat&logo=github&logoColor=white)](https://cli.github.com)
[![License](https://img.shields.io/badge/License-MIT-green?style=flat)](LICENSE)

---

### 1. Project Description
**Worktree & Workspace Companion** is an ultra-lightweight, native system tray utility and Spotlight-style floating dashboard for Windows designed to streamline developer workflows with Git Worktrees and multi-account GitHub CLI setups.

#### ✨ Core Capabilities:
- 📊 **Active Worktrees Dashboard**: Discovers local repositories, parses active worktrees, detached heads, locked states, and dirty working trees with zero console flickering.
- 💻 **Independent IDE & Terminal Launchers**: Configurable 1-click launching for preferred code editors (VS Code, Antigravity IDE, Cursor, Windsurf) and consoles (Windows Terminal, PowerShell, CMD, Git Bash, AGY CLI) with optional terminal quick-button toggle.
- 🧹 **Orphaned Worktree Cleaner**: Safely identifies worktrees whose remote upstream branch has been deleted or merged, equipped with pre-flight dirty checks to prevent accidental loss of uncommitted work.
- 🌿 **Branch Cleaner & Inline Repo Branch Drawer**: Inspect unmounted local branches right inside each repository card (collapsible drawer to spin up a worktree or delete a stale branch in 1 click) or switch to the dedicated **Branches** view for cross-repository bulk cleanup with shared `@account` filtering. Default and checked-out branches remain strictly protected.
- 🔄 **1-Click GitHub CLI Profile Switcher**: Reads local GitHub CLI `hosts.yml` profiles in `< 1 ms` with zero network lag and toggles between personal and corporate identities (`gh auth switch`) to prevent author or HTTPS credential mismatch.
- ⚡ **1-Click Sync to Main & 2-Zone Quick Actions**: Bring all watched (or currently filtered) repositories back to `main`/`master` with `git fetch --all --prune` + `git pull --ff-only` in 1 click — safely skipping dirty roots or locked branches and sequencing `gh auth` per `@account` group — alongside bounded bulk cleanup presets (`Discard Changes`, `Nuke Worktrees`, `Clean Branches`, and `Total Fresh Start`) guarded by pre-flight impact audits and armed confirmations.
- 🪟 **Desktop Window with System Tray & Memory Suspension**: Resides silently in the Windows system tray, automatically suspending WebView2 memory (`TrySuspend` + low memory target) when hidden and waking instantaneously next to the tray icon.
  - **Toggle**: single-click the tray icon, or press **Alt+Space** from anywhere (global shortcut; if another app already owns it, the tray still works).
  - **Hide**: the window's **X** and **Esc** (with no dialog open) hide the panel to the tray instead of quitting; quit from the tray menu.
  - **Always on Top (Pin)**: the window stays visible as a standard desktop application without disappearing when moved or blurred; clicking the **Pin** button toggles *Always on Top* so it stays above other windows. The pin state is saved and restored on next launch.

#### 🎬 Visual Product Interface:
Each worktree row displays the **Git Branch Badge** (interactive button to switch branches) and the **Physical Folder Path** (directory name referenced by CLI tools and AI agents) side-by-side:
```text
┌──────────────────────────────────────────────────────────────────────────┐
│ [Icon] WORKSPACE COMPANION             [▦/▤ View] [+ New] [@gh-user] [⚙] [⚡] [📌] [↻]│ Top Toolbar
├──────────────────────────────────────────────────────────────────────────┤
│ 🔍 Filter worktree, branch or path...                                    │ Quick Search
├──────────────────────────────────────────────────────────────────────────┤
│ [📁 workspace-companion] [3 worktrees] [@AnaCataVC]        [Select All] [🧹 Clean]│ Repo Section Header
│                                                                          │
│  ⚓ [ ⎇ main ▼ ]             workspace-companion  [● clean]      [🚀] [>_] [📁]    │ Root Worktree
│  ├─ [ ⎇ feat/e2e-benchmarks▼] companion-benchmarks [▲ Orphan]     [🚀] [>_] [📁] [🗑]│ Linked Worktree 1
│  └─ [ ⎇ fix/lock-safety   ▼] companion-safety     [● dirty (2)]  [🚀] [>_] [📁] [🗑]│ Linked Worktree 2
│                                                                          │
│  [+ Fast Worktree: branch-name                       ] [⚡ Create & Launch]│ Inline Quick Creator
├──────────────────────────────────────────────────────────────────────────┤
│ [ 2 worktrees selected ]                          [✕ Cancel] [🗑 Delete Selected]│ Floating Batch Bar
└──────────────────────────────────────────────────────────────────────────┘
```
For a comprehensive breakdown of all toolbar buttons, status indicators, and view density modes, see the **[User Interface & Navigation Guide](docs/ui-guide.md)**.

---

### 2. Safety Model & Data Protection Guardrails

Worktree & Workspace Companion automates high-consequence Git operations without sacrificing repository integrity or risking uncommitted developer work:

1. 🛡️ **Dirty-State Preflight Guard**: Before deleting any worktree or switching branches, the engine executes a non-destructive pre-flight audit via `git status --porcelain`. Worktrees with uncommitted, unstaged, or untracked changes cannot be removed without explicit two-stage override.
2. 🔍 **Unpushed-Commit & Remote Sync Audit**: Prior to destructive bulk actions (such as Quick Actions or Branch Cleaner), the system audits commits against upstream (`@{u}`) and push targets (`@{push}`). Any unpushed local commit is flagged in the impact summary with commit count and author metadata.
3. 🔒 **Protected & Checked-Out Invariants**: The repository's default branch (`main` / `master`) and any branch currently checked out in an active worktree are strictly protected. They cannot be deleted or forced-deleted under any circumstance.
4. 🔄 **Latest-State Revalidation**: Target states are dynamically re-verified against the physical filesystem immediately before batch deletion begins, preventing race conditions or execution on stale filter results.
5. ⏱️ **Two-Stage Arming & Confirmation Barriers**: High-impact bulk cleanups feature armed confirmation triggers: destructive presets require a 3-second arming delay or explicit typed confirmation (`"RESET"` or `"FORCE"`).
6. 📁 **Windows Long Paths & Verbatim Filesystem Resilience**: To prevent `Filename too long` (`ENAMETOOLONG`) or `AccessDenied (os error 5)` on deep folder structures (e.g. nested `node_modules`), directory cleanup uses Windows verbatim paths (`\\?\`), automatically strips `FILE_ATTRIBUTE_READONLY` flags before deletion, and safely unlinks symlinks/junctions without recursing into target trees.

---

### 3. Technologies Used
- **Backend**: Rust 1.97+, Tauri v2 (`tauri::tray::TrayIconBuilder`, `tauri-plugin-positioner`, `tauri-plugin-global-shortcut`, `tauri-plugin-single-instance`).
- **Frontend**: Svelte 5, TypeScript, Tailwind CSS, Lucide Icons.
- **Protocols & OS Integration**: Git Porcelain & `for-each-ref` Protocols, GitHub CLI (`gh` + local `hosts.yml`), Windows Win32 & WebView2 Memory Suspension APIs (`CREATE_NO_WINDOW`, `ICoreWebView2_3::TrySuspend`).

---

### 4. Key Learnings & Architectural Decisions
- **Subprocess Ergonomics in Windows**: Avoiding flashing terminal prompts when executing background developer CLIs requires low-level process creation flags (`CREATE_NO_WINDOW = 0x08000000`).
- **IDE vs. CLI Disambiguation**: Differentiating between GUI desktop applications (e.g. `Antigravity.exe`) and command-line companion utilities (`agy.exe`) — resolving `PATH` directly in Rust without spawning `where.exe` — ensures predictable, zero-console workspace launching.
- **Resilient Configuration Migration**: Using `#[serde(default)]` in Rust and nullish coalescing in TypeScript guarantees zero data loss and prevents deserialization crashes when extending configuration schemas.
- **Safety Guardrails in Tooling**: Automating `git worktree remove` demands pre-flight dirty checks (`git status --porcelain`) before triggering destructive actions, alongside fail-closed error propagation when verifying branch deletion safety.
- **Unified Single-Pass Context & Delta-Patch Updates**: Resolving the default branch via direct `.git/` inspection (`0` subprocesses) and consolidating branch, upstream `[gone]`, merge reachability, and commit metadata into a single `git for-each-ref` call cuts context subprocesses **15x–30x** on multi-worktree repositories ([see benchmark](docs/benchmarks/context-caching-benchmark.md)); patching in-memory state and batching scan events via `requestAnimationFrame` keeps the UI responsive without full rescans.
- **Bounded Concurrency & WebView2 Suspension**: Executing inter-repository Git operations on a bounded Rayon worker pool (`2..=6` threads) while keeping intra-repository steps strictly sequential prevents `.git/index.lock` collisions and Windows Defender CPU storms, while `ICoreWebView2_3::TrySuspend` trims idle background RAM in the system tray.

---

### 5. Local Setup Instructions

#### Prerequisites
- [Node.js](https://nodejs.org/) (v20+ recommended) & `npm`
- [Rust & Cargo](https://rustup.rs/) (v1.80+)
- [Git](https://git-scm.com/) & [GitHub CLI](https://cli.github.com/)

#### Installation & Development
```powershell
# 1. Clone the repository
git clone https://github.com/AnaCataVC/workspace-companion.git
cd workspace-companion

# 2. Install frontend dependencies
npm install

# 3. Run in desktop development mode (with Hot Module Reloading)
npx tauri dev

# 4. Run frontend standalone preview
npm run dev
```

#### Automated Testing & Verification
Workspace Companion maintains a comprehensive automated test pyramid across both backend Rust services and frontend Svelte components:

```powershell
# Run backend Rust test suite (Unit, Integration & Benchmarks)
cd src-tauri; cargo test; cd ..

# Run reproducible unified context caching benchmark (15x-30x subprocess reduction)
cd src-tauri; cargo test --test context_caching_benchmark -- --nocapture; cd ..

# Check frontend types and production build
npm run check
npm run build
```

**Quality Gates Automated in CI:**
- 🛡️ **Disposable Git Repositories**: Real temporary repositories created via `tempfile` testing orthogonal integration scenarios across clean/dirty worktrees, detached `HEAD`, remote-gone upstream branches, merged branches, protected/default branch guards, unpushed commit audits, locked worktrees (`git worktree lock`), long paths, and safe directory removal.
- ⚡ **Zero Regressions & Bounded Concurrency**: 100% automated test pass rate with strict concurrency boundaries (bounded Rayon pool across repos; strictly sequential within each repo to eliminate `.git/index.lock` collisions).

---

### 6. Documentation & Architectural Decisions
- 🧭 [User Interface & Navigation Guide](docs/ui-guide.md)
- 📖 [Technical Architecture & Design](docs/architecture.md)
- 📊 [Benchmark: Subprocess Reduction & Unified Context Caching](docs/benchmarks/context-caching-benchmark.md)
- 🏛️ [Architectural Decision Records (ADRs)](docs/adr/)
  - [ADR 0001: Tauri v2 System Tray & Window Positioning](docs/adr/0001-tauri-v2-system-tray-and-window-positioning.md)
  - [ADR 0002: Windows Subprocess Creation Flag](docs/adr/0002-windows-subprocess-no-window-flag.md)
  - [ADR 0003: Git Porcelain Protocol & Pre-flight Safety](docs/adr/0003-git-porcelain-preflight-safety.md)
  - [ADR 0004: Dual IDE & Terminal Separation and Subprocess Launcher Hardening](docs/adr/0004-ide-terminal-separation-and-subprocess-hardening.md)
  - [ADR 0005: Delta-Patch State Updates and Repo-Wide Context Caching Over Full Rescans](docs/adr/0005-delta-patch-state-and-repo-context-caching.md)
  - [ADR 0006: Branch Cleaner Safety Guards](docs/adr/0006-branch-cleaner-safety-guards.md)
  - [ADR 0007: Quick Actions and Atomic Bulk Cleanup Architecture](docs/adr/0007-quick-actions-and-atomic-bulk-cleanup.md)
  - [ADR 0008: Unified Git Ref Queries, Local GitHub CLI Config Parsing & WebView2 Suspension](docs/adr/0008-unified-git-queries-local-gh-config-and-webview2-suspension.md)
  - [Formal Contract: Quick Actions & Bulk Cleanup](docs/contracts/quick-actions-and-bulk-cleanup.contract.md)
- 🤝 [Contributing Guidelines](CONTRIBUTING.md)

---

## License

This project is licensed under the MIT License. See [LICENSE](LICENSE) for details.
