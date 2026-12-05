# Benchmark: Subprocess Reduction & Unified Context Caching (ADR 0005 & ADR 0008)

This benchmark provides reproducible empirical evidence for the repository context optimizations documented in [ADR 0005](../adr/0005-delta-patch-state-and-repo-context-caching.md) and [ADR 0008](../adr/0008-unified-git-queries-local-gh-config-and-webview2-suspension.md).

---

## 1. Problem Statement & Hypothesis

Prior to context caching, each worktree entry in a repository independently queried repo-wide Git facts:
1. `git symbolic-ref` / default branch resolution (`1–2` calls).
2. `git branch -vv` to detect upstream deletion (`[gone]`) (`1` call).
3. `git branch --merged <default_branch>` to detect merged branches (`1` call).

In a repository with $N$ worktrees, this naive approach spawned $3N$ to $5N$ subprocesses, resulting in linear $O(N)$ execution latency and `CreateProcessW` / Windows Defender filter contention.

### Architectural Optimization
`GitService::build_repo_orphan_context` resolves the default branch via direct `.git/` filesystem inspection (`0` subprocesses) and captures all local branch tips, upstream `[gone]` flags, merge reachability (`%(ahead-behind:...)`), and commit metadata in **1 single `git for-each-ref` subprocess** per repository. All $N$ worktrees and the Branch Cleaner then evaluate status in memory in $O(1)$ lookups.

---

## 2. Reproducible Empirical Results

The benchmark executes against a real, disposable temporary Git repository created via `tempfile` across varying worktree/branch densities.

### Test Execution Command
```powershell
cd src-tauri
cargo test --test context_caching_benchmark -- --nocapture
```

### Benchmark Measurement Matrix

| Worktrees ($N$) | Naive Subprocesses | Unified Subprocesses | Subprocess Reduction | Latency: Naive | Latency: Unified | Effective Speedup |
| :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **1** | 3 | 1 | **3.0x** | ~423 ms | ~153 ms | **2.8x** |
| **3** | 9 | 1 | **9.0x** | ~1,556 ms | ~118 ms | **13.2x** |
| **5** | 15 | 1 | **15.0x** | ~1,974 ms | ~105 ms | **18.9x** |
| **10** | 30 | 1 | **30.0x** | ~4,126 ms | ~128 ms | **32.3x** |

> **Key Takeaway:** For a repository with 5 worktrees, context subprocess spawning drops by **15.0x** (15 processes down to 1) and latency drops from **~1.97 seconds to ~105 milliseconds** (**18.9x** faster). At 10 worktrees, latency drops from **~4.13 seconds to ~128 milliseconds** (**32.3x** faster).

---

## 3. Output Parity & Invariant Verification

The benchmark asserts across every tested density $N \in \{1, 3, 5, 10\}$ that:
$$\text{Output}(\text{Naive}) \equiv \text{Output}(\text{Unified})$$

Both engines produce identical boolean status tuples `(is_merged, is_remote_gone)` for every evaluated branch, guaranteeing zero behavioral drift.
