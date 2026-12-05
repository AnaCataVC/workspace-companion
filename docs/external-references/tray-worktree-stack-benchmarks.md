> **Created:** 2026-08-19
> **Last Updated:** 2026-12-04

# Architectural & Stack Benchmarks: Worktree & Workspace Companion

Research reference for the system tray desktop micro-tool managing Git Worktrees and GitHub CLI profiles on Windows.

---

## 1. System Tray Framework Comparison

### A. Tauri v2 (Rust + WebView2) — *Selected Stack*
- **Tray & Shortcut Support**: Native first-class support in Tauri v2 (`tauri::tray::TrayIconBuilder`, `tauri-plugin-positioner`, `tauri-plugin-global-shortcut`, `tauri-plugin-single-instance`).
- **Memory Footprint**:
  - Active window: ~85–120 MB RAM (with `--renderer-process-limit=1` and disabled unused Chromium features).
  - Hidden in tray: ~25–35 MB RAM via WebView2 suspension (`ICoreWebView2Controller::SetIsVisible(false)` + `COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW` + `ICoreWebView2_3::TrySuspend`), resuming instantaneously on tray click or `Alt+Space` ([ADR 0008](../adr/0008-unified-git-queries-local-gh-config-and-webview2-suspension.md)).
- **Installer Size**: ~4–6 MB NSIS Setup installer (leverages OS-provided WebView2 on Windows 10/11).
- **Subprocess & Filesystem Ergonomics**: `std::process::Command` with `CREATE_NO_WINDOW (0x08000000)`, verbatim long paths (`\\?\`), bounded Rayon concurrency, and sub-millisecond direct `.git/` & `hosts.yml` reads.
- **Reference**: https://v2.tauri.app

### B. .NET 8/9/10 + WPF (C# + DirectX)
- **Tray & Shortcut Support**: No built-in tray or global hotkey controls in WPF core; requires third-party packages (`H.NotifyIcon.Wpf`) or `System.Windows.Forms` interop plus Win32 `RegisterHotKey` P/Invoke.
- **Memory Footprint**: ~35–70 MB RAM (managed CLR + GC + DirectX surface, no Chromium process).
- **Installer Size**: ~3–5 MB framework-dependent (requires separate `.NET Desktop Runtime` installation) or **~55–75 MB** self-contained (WPF does not support `NativeAOT` or full IL trimming).
- **Task Execution Latency**: Identical to Rust when shelling out to `git.exe`/`gh.exe` because latency is bounded by Windows `CreateProcessW` and Defender filter hooks; `LibGit2Sharp` lags behind modern Git worktree extensions.
- **UI Productivity & Portability**: Verbose `ControlTemplate`/`ResourceDictionary` XAML styling for custom Spotlight/pastel themes; permanently Windows-only.
- **Verdict**: Rejected in favor of optimizing the existing Tauri v2 + Rust pipeline ([ADR 0008](../adr/0008-unified-git-queries-local-gh-config-and-webview2-suspension.md)).

### C. Wails v2 / v3 (Go + WebView2)
- **Tray Support**: Wails v2 lacks an official native tray API; Wails v3 introduced `SystemTray` while still in preview.
- **Memory Footprint**: ~40–70 MB RAM (plus WebView2 processes unless manually suspended).
- **Verdict**: Tauri v2 provides stronger stable tray, single-instance, and positioning plugins on Windows.

### D. Electron (Node.js + Bundled Chromium)
- **Tray Support**: Native `Tray` API in Electron core.
- **Memory Footprint**: ~150–300+ MB RAM; installer ~80–120 MB.
- **Verdict**: Unnecessarily heavy for a resident system tray utility.

---

## 2. Git Worktree & GitHub CLI Protocols

### Git Worktree & Unified Reference Protocol
- **Worktree Topology**: `git worktree list --porcelain` parses active, bare, detached, locked, and prunable worktrees cleanly across any system locale.
- **Default Branch Fast-Path**: Direct Rust inspection of `.git/refs/remotes/origin/HEAD`, `.git/refs/heads/main`, `.git/refs/heads/master`, and `.git/packed-refs` (including linked worktree `commondir` resolution) with `0` subprocesses.
- **Single-Pass Branch, Orphan & Commit Snapshot**:
  ```text
  git for-each-ref --format=%(refname:lstrip=2)%1f%(objectname)%1f%(objectname:short)%1f%(upstream:track)%1f%(ahead-behind:refs/heads/<default>)%1f%(authorname)%1f%(committerdate:relative)%1f%(subject) refs/heads
  ```
  Captures `[gone]` upstreams, merged reachability (`ahead == 0`), and commit metadata in **1 subprocess per repository** (with fallback for Git < 2.41).
- **Working-Tree Dirty Check**: `git status --porcelain=v1 --no-ahead-behind` preserves full Git LFS, `.gitattributes`, and `core.autocrlf` accuracy without unnecessary commit-graph walks.

### GitHub CLI Protocol
- **Instant Local Account Discovery**: Parse `%APPDATA%\GitHub CLI\hosts.yml` (or `GH_CONFIG_DIR/hosts.yml`) directly in `< 1 ms` without network roundtrips or token reads; fall back to `gh auth status` only when local config is absent.
- **Account Switch**: `gh auth switch -u <username> --hostname github.com`.
