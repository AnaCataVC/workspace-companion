use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

// Flag to prevent command prompt window from popping up on Windows
#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorktreeEntry {
    pub path: String,
    pub head: String,
    pub branch: Option<String>,
    pub bare: bool,
    pub locked: Option<String>,
    pub prunable: Option<String>,
    #[serde(rename = "isMain")]
    pub is_main: bool,
    #[serde(rename = "isOrphaned")]
    pub is_orphaned: bool,
    #[serde(rename = "orphanReason")]
    pub orphan_reason: Option<String>,
    /// Status of the branch this worktree has checked out, so the worktree view can say *why* a
    /// worktree is disposable instead of only that it is. Same source as the branch cleaner's own
    /// flags (`branch_status_flags`), so the two views can never disagree.
    #[serde(rename = "isBranchMerged")]
    pub is_branch_merged: bool,
    #[serde(rename = "isBranchRemoteGone")]
    pub is_branch_remote_gone: bool,
    #[serde(rename = "isDirty")]
    pub is_dirty: bool,
    #[serde(rename = "uncommittedFilesCount")]
    pub uncommitted_files_count: Option<usize>,
    #[serde(rename = "lastCommitMessage")]
    pub last_commit_message: Option<String>,
    #[serde(rename = "lastCommitAuthor")]
    pub last_commit_author: Option<String>,
    #[serde(rename = "lastCommitDate")]
    pub last_commit_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeDiffSummary {
    pub files_changed: usize,
    pub insertions: usize,
    pub deletions: usize,
    pub summary_text: String,
    pub modified_files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorInfo {
    pub id: String,
    pub name: String,
    pub is_available: bool,
    pub icon_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchEntry {
    pub name: String,
    pub short_name: String,
    pub is_remote: bool,
    pub is_current: bool,
    pub is_locked_by_other: bool,
    pub locked_worktree_path: Option<String>,
    pub last_commit_sha: Option<String>,
    pub last_commit_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeBranchesResponse {
    pub repo_path: String,
    pub worktree_path: String,
    pub current_branch: Option<String>,
    pub branches: Vec<BranchEntry>,
}

/// A local branch with the status the branch cleaner needs, independent of whether it has a
/// worktree at all — unlike `BranchEntry`, which is scoped to one worktree's checkout context.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchStatusEntry {
    pub repo_path: String,
    pub name: String,
    pub is_current: bool,
    pub is_default: bool,
    pub is_merged: bool,
    pub is_remote_gone: bool,
    pub is_checked_out: bool,
    pub checked_out_worktree_path: Option<String>,
    pub last_commit_sha: Option<String>,
    pub last_commit_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckoutBranchResult {
    pub success: bool,
    pub new_branch: String,
    pub head_sha: String,
    pub message: String,
    pub worktree_info: WorktreeEntry,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestWorktreePathResult {
    pub suggested_path: String,
    pub already_exists: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateWorktreeResult {
    pub success: bool,
    pub worktree_path: String,
    pub branch_name: String,
    pub message: String,
    pub worktree_info: WorktreeEntry,
}

/// Snapshot of a single local branch captured in one `git for-each-ref` invocation.
#[derive(Debug, Clone)]
pub struct LocalBranchSnapshot {
    pub name: String,
    pub full_sha: String,
    pub short_sha: String,
    pub is_remote_gone: bool,
    pub is_merged: bool,
    pub author: String,
    pub relative_date: String,
    pub subject: String,
}

/// Repo-wide git state needed to evaluate branch/orphan metadata and commit info in a single pass.
#[derive(Debug, Clone)]
pub struct RepoOrphanContext {
    pub default_branch: String,
    pub branches: Vec<LocalBranchSnapshot>,
    branch_index: HashMap<String, usize>,
    pub commit_by_sha: HashMap<String, (Option<String>, Option<String>, Option<String>)>,
    pub branch_query_error: Option<String>,
}

pub struct GitService;

impl GitService {
    /// Shared bounded Rayon worker pool for inter-repository Git operations so scans and batch
    /// actions do not unleash dozens of simultaneous `git.exe` spawns on high-core machines.
    pub fn repo_pool() -> &'static rayon::ThreadPool {
        static POOL: OnceLock<rayon::ThreadPool> = OnceLock::new();
        POOL.get_or_init(|| {
            let threads = std::thread::available_parallelism()
                .map(|n| n.get().clamp(2, 6))
                .unwrap_or(4);
            rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .thread_name(|idx| format!("wc-git-{}", idx))
                .build()
                .expect("Failed to initialize bounded Git worker pool")
        })
    }
    /// Builds a Command configured to run silently without spawning a terminal window on Windows.
    pub fn build_command<P: AsRef<Path>>(working_dir: P, args: &[&str]) -> Command {
        let mut cmd = Command::new("git");
        cmd.current_dir(working_dir);

        #[cfg(target_os = "windows")]
        {
            cmd.arg("-c");
            cmd.arg("core.longpaths=true");
        }

        cmd.args(args);
        cmd.stdin(Stdio::null());
        cmd.env("GIT_TERMINAL_PROMPT", "0");
        cmd.env("GIT_OPTIONAL_LOCKS", "0");

        #[cfg(target_os = "windows")]
        {
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        cmd
    }

    /// Runs a git command and returns its standard output as a trimmed string.
    pub fn run_git<P: AsRef<Path>>(working_dir: P, args: &[&str]) -> Result<String, String> {
        let mut cmd = Self::build_command(working_dir, args);
        let output = cmd.output().map_err(|e| format!("Failed to execute git: {}", e))?;

        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            Err(if stderr.is_empty() {
                format!("Git exited with status: {}", output.status)
            } else {
                stderr
            })
        }
    }

    /// Parses `git worktree list --porcelain` output.
    pub fn parse_worktree_porcelain(raw_output: &str) -> Vec<WorktreeEntry> {
        let mut entries = Vec::new();
        let mut current_path: Option<String> = None;
        let mut current_head: Option<String> = None;
        let mut current_branch: Option<String> = None;
        let mut current_bare = false;
        let mut current_locked: Option<String> = None;
        let mut current_prunable: Option<String> = None;

        for line in raw_output.lines() {
            let line = line.trim();
            if line.is_empty() {
                if let Some(path) = current_path.take() {
                    entries.push(WorktreeEntry {
                        path,
                        head: current_head.take().unwrap_or_default(),
                        branch: current_branch.take(),
                        bare: current_bare,
                        locked: current_locked.take(),
                        prunable: current_prunable.take(),
                        is_main: false,
                        is_orphaned: false,
                        orphan_reason: None,
                        is_branch_merged: false,
                        is_branch_remote_gone: false,
                        is_dirty: false,
                        uncommitted_files_count: None,
                        last_commit_message: None,
                        last_commit_author: None,
                        last_commit_date: None,
                    });
                }
                current_bare = false;
                continue;
            }

            if let Some(path) = line.strip_prefix("worktree ") {
                current_path = Some(path.to_string());
            } else if let Some(head) = line.strip_prefix("HEAD ") {
                current_head = Some(head.to_string());
            } else if let Some(branch) = line.strip_prefix("branch ") {
                current_branch = Some(branch.to_string());
            } else if line == "bare" {
                current_bare = true;
            } else if let Some(locked) = line.strip_prefix("locked ") {
                current_locked = Some(locked.to_string());
            } else if line == "locked" {
                current_locked = Some("Locked".to_string());
            } else if let Some(prunable) = line.strip_prefix("prunable ") {
                current_prunable = Some(prunable.to_string());
            }
        }

        // Catch last entry if output didn't end with a newline
        if let Some(path) = current_path.take() {
            entries.push(WorktreeEntry {
                path,
                head: current_head.take().unwrap_or_default(),
                branch: current_branch.take(),
                bare: current_bare,
                locked: current_locked.take(),
                prunable: current_prunable.take(),
                is_main: false,
                is_orphaned: false,
                orphan_reason: None,
                is_branch_merged: false,
                is_branch_remote_gone: false,
                is_dirty: false,
                uncommitted_files_count: None,
                last_commit_message: None,
                last_commit_author: None,
                last_commit_date: None,
            });
        }

        entries
    }

    /// Fetches on-demand git diff summary and modified file list for popover previews without overhead.
    pub fn get_diff_summary<P: AsRef<Path>>(worktree_path: P) -> Result<WorktreeDiffSummary, String> {
        let wt = worktree_path.as_ref();
        if !wt.exists() {
            return Err(format!("Worktree path does not exist: {}", wt.display()));
        }

        let mut modified_files = Vec::new();
        if let Ok(status_out) = Self::run_git(wt, &["status", "--porcelain=v1"]) {
            for line in status_out.lines().take(20) {
                let trimmed = line.trim();
                if !trimmed.is_empty() {
                    modified_files.push(trimmed.to_string());
                }
            }
        }

        let shortstat = Self::run_git(wt, &["diff", "--shortstat"]).unwrap_or_default();
        let mut files_changed = 0;
        let mut insertions = 0;
        let mut deletions = 0;

        for part in shortstat.split(',') {
            let p = part.trim();
            if p.contains("file changed") || p.contains("files changed") {
                if let Some(num_str) = p.split_whitespace().next() {
                    files_changed = num_str.parse().unwrap_or(0);
                }
            } else if p.contains("insertion") {
                if let Some(num_str) = p.split_whitespace().next() {
                    insertions = num_str.parse().unwrap_or(0);
                }
            } else if p.contains("deletion") {
                if let Some(num_str) = p.split_whitespace().next() {
                    deletions = num_str.parse().unwrap_or(0);
                }
            }
        }

        if files_changed == 0 && !modified_files.is_empty() {
            files_changed = modified_files.len();
        }

        let summary_text = if shortstat.is_empty() {
            if modified_files.is_empty() {
                "Clean working tree".to_string()
            } else {
                format!("{} modified/untracked files", modified_files.len())
            }
        } else {
            shortstat
        };

        Ok(WorktreeDiffSummary {
            files_changed,
            insertions,
            deletions,
            summary_text,
            modified_files,
        })
    }

    /// Checks if a worktree directory has uncommitted or untracked changes (`git status --porcelain`).
    pub fn check_dirty_status<P: AsRef<Path>>(worktree_path: P) -> (bool, usize) {
        if !worktree_path.as_ref().exists() {
            return (false, 0);
        }

        match Self::run_git(
            worktree_path,
            &["status", "--porcelain=v1", "--no-ahead-behind"],
        ) {
            Ok(output) => {
                let lines: Vec<&str> = output.lines().filter(|l| !l.trim().is_empty()).collect();
                (!lines.is_empty(), lines.len())
            }
            Err(_) => (false, 0),
        }
    }

    /// Fetches the last commit message, author, and date for a worktree.
    pub fn get_last_commit_info<P: AsRef<Path>>(
        worktree_path: P,
    ) -> (Option<String>, Option<String>, Option<String>) {
        if !worktree_path.as_ref().exists() {
            return (None, None, None);
        }

        // Format: %s|||%an|||%cr
        match Self::run_git(worktree_path, &["log", "-1", "--format=%s|||%an|||%cr"]) {
            Ok(log_line) => {
                let parts: Vec<&str> = log_line.split("|||").collect();
                let msg = parts.get(0).map(|s| s.to_string());
                let author = parts.get(1).map(|s| s.to_string());
                let date = parts.get(2).map(|s| s.to_string());
                (msg, author, date)
            }
            Err(_) => (None, None, None),
        }
    }

    /// Fetches commit metadata (message, author, relative date) for multiple commit hashes
    /// in a single Git subprocess invocation from the repository root.
    pub fn get_batch_commit_info<P: AsRef<Path>>(
        repo_root: P,
        commit_shas: &[&str],
    ) -> HashMap<String, (Option<String>, Option<String>, Option<String>)> {
        let mut results = HashMap::new();
        if commit_shas.is_empty() {
            return results;
        }

        // Deduplicate and filter to valid hex hashes (at least 7 hex chars)
        let mut unique_shas: Vec<&str> = commit_shas
            .iter()
            .copied()
            .filter(|s| {
                let trimmed = s.trim();
                trimmed.len() >= 7 && trimmed.chars().all(|c| c.is_ascii_hexdigit())
            })
            .collect();
        unique_shas.sort_unstable();
        unique_shas.dedup();

        if unique_shas.is_empty() {
            return results;
        }

        // Format: %H|||%s|||%an|||%cr
        let mut args = vec!["show", "-s", "--format=%H|||%s|||%an|||%cr"];
        args.extend(unique_shas.iter().copied());

        if let Ok(output) = Self::run_git(repo_root, &args) {
            for line in output.lines() {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let parts: Vec<&str> = trimmed.split("|||").collect();
                if let Some(hash) = parts.get(0) {
                    let msg = parts.get(1).map(|s| s.to_string());
                    let author = parts.get(2).map(|s| s.to_string());
                    let date = parts.get(3).map(|s| s.to_string());
                    results.insert(hash.to_string(), (msg, author, date));
                }
            }
        }

        results
    }

    /// Resolves the shared `.git` directory for a repository root, linked worktree, or bare repo
    /// directly via filesystem inspection without spawning a subprocess. Returns `None` if not
    /// found or if the repository uses the experimental `reftable` ref backend.
    pub fn resolve_common_git_dir(path: &Path) -> Option<PathBuf> {
        let dot_git = path.join(".git");
        let common_dir = if dot_git.is_dir() {
            dot_git
        } else if dot_git.is_file() {
            let content = std::fs::read_to_string(&dot_git).ok()?;
            let gitdir_raw = content
                .lines()
                .find_map(|l| l.trim().strip_prefix("gitdir:"))?
                .trim();
            let gitdir = {
                let candidate = Path::new(gitdir_raw);
                if candidate.is_absolute() {
                    candidate.to_path_buf()
                } else {
                    path.join(candidate)
                }
            };
            if let Ok(rel_common) = std::fs::read_to_string(gitdir.join("commondir")) {
                let trimmed = rel_common.trim();
                if !trimmed.is_empty() {
                    gitdir.join(trimmed)
                } else {
                    gitdir
                }
            } else {
                gitdir
            }
        } else if path.join("HEAD").is_file() && path.join("refs").is_dir() {
            path.to_path_buf()
        } else {
            return None;
        };

        if common_dir.join("reftable").is_dir() {
            return None;
        }
        Some(common_dir)
    }

    fn read_symref_from_git_dir(common_dir: &Path, ref_path: &str) -> Option<String> {
        let content = std::fs::read_to_string(common_dir.join(ref_path)).ok()?;
        let first_line = content.lines().next()?.trim();
        first_line
            .strip_prefix("ref:")
            .map(|target| target.trim().to_string())
    }

    fn ref_exists_in_git_dir(
        common_dir: &Path,
        ref_path: &str,
        packed_refs: Option<&str>,
    ) -> bool {
        if common_dir.join(ref_path).is_file() {
            return true;
        }
        if let Some(packed) = packed_refs {
            return packed.lines().any(|line| {
                let trimmed = line.trim();
                !trimmed.is_empty()
                    && !trimmed.starts_with('#')
                    && !trimmed.starts_with('^')
                    && trimmed.split_whitespace().nth(1) == Some(ref_path)
            });
        }
        false
    }

    /// Parses unified `git for-each-ref` output containing `\x1f`-delimited fields including
    /// `%(ahead-behind:refs/heads/<default>)`.
    pub fn parse_for_each_ref_with_ahead_behind(
        raw_output: &str,
        default_branch: &str,
    ) -> Vec<LocalBranchSnapshot> {
        let mut branches = Vec::new();
        for line in raw_output.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.splitn(8, '\x1f').collect();
            if parts.len() < 8 {
                continue;
            }
            let name = parts[0].trim().to_string();
            if name.is_empty() {
                continue;
            }
            let full_sha = parts[1].trim().to_string();
            let short_sha = parts[2].trim().to_string();
            let upstream_track = parts[3].trim();
            let ahead_behind = parts[4].trim();
            let author = parts[5].trim().to_string();
            let relative_date = parts[6].trim().to_string();
            let subject = parts[7].trim().to_string();

            let is_remote_gone = upstream_track == "[gone]" || upstream_track.contains(": gone]");
            let ahead_zero = ahead_behind.split_whitespace().next() == Some("0");
            let is_merged = name != default_branch && name != "master" && ahead_zero;

            branches.push(LocalBranchSnapshot {
                name,
                full_sha,
                short_sha,
                is_remote_gone,
                is_merged,
                author,
                relative_date,
                subject,
            });
        }
        branches
    }

    fn build_context_from_snapshots(
        default_branch: String,
        branches: Vec<LocalBranchSnapshot>,
        branch_query_error: Option<String>,
    ) -> RepoOrphanContext {
        let mut branch_index = HashMap::with_capacity(branches.len());
        let mut commit_by_sha = HashMap::with_capacity(branches.len());

        for (idx, b) in branches.iter().enumerate() {
            branch_index.insert(b.name.clone(), idx);
            if !b.full_sha.is_empty() {
                commit_by_sha.insert(
                    b.full_sha.clone(),
                    (
                        Some(b.subject.clone()),
                        Some(b.author.clone()),
                        Some(b.relative_date.clone()),
                    ),
                );
            }
        }

        RepoOrphanContext {
            default_branch,
            branches,
            branch_index,
            commit_by_sha,
            branch_query_error,
        }
    }

    /// Computes repo-wide branch, orphan, and commit metadata in a single `git for-each-ref`
    /// invocation (plus pure-Rust `.git/` inspection for the default branch), falling back
    /// gracefully if an older Git version lacks `%(ahead-behind:...)`.
    pub fn build_repo_orphan_context<P: AsRef<Path>>(repo_root: P) -> RepoOrphanContext {
        let repo_root_ref = repo_root.as_ref();
        let common_dir = Self::resolve_common_git_dir(repo_root_ref);
        let packed_refs = common_dir
            .as_ref()
            .and_then(|dir| std::fs::read_to_string(dir.join("packed-refs")).ok());

        let default_branch = if let Some(ref dir) = common_dir {
            Self::get_default_branch_from_git_dir(dir, packed_refs.as_deref())
                .unwrap_or_else(|| "main".to_string())
        } else {
            Self::get_default_branch(repo_root_ref).unwrap_or_else(|| "main".to_string())
        };

        let has_local_default = match common_dir {
            Some(ref dir) => Self::ref_exists_in_git_dir(
                dir,
                &format!("refs/heads/{}", default_branch),
                packed_refs.as_deref(),
            ),
            None => true,
        };

        if has_local_default {
            let format_arg = format!(
                "--format=%(refname:lstrip=2)%1f%(objectname)%1f%(objectname:short)%1f%(upstream:track)%1f%(ahead-behind:refs/heads/{})%1f%(authorname)%1f%(committerdate:relative)%1f%(subject)",
                default_branch
            );
            if let Ok(raw) = Self::run_git(repo_root_ref, &["for-each-ref", &format_arg, "refs/heads"]) {
                let snapshots = Self::parse_for_each_ref_with_ahead_behind(&raw, &default_branch);
                return Self::build_context_from_snapshots(default_branch, snapshots, None);
            }
        }

        // Fallback when local default branch ref does not exist yet or Git < 2.41 lacks %(ahead-behind:)
        let fallback_fmt = "--format=%(refname:lstrip=2)%1f%(objectname)%1f%(objectname:short)%1f%(upstream:track)%1f%(authorname)%1f%(committerdate:relative)%1f%(subject)";
        let (raw_fallback, query_error) =
            match Self::run_git(repo_root_ref, &["for-each-ref", fallback_fmt, "refs/heads"]) {
                Ok(out) => (out, None),
                Err(err) => (String::new(), Some(err)),
            };

        let merged_set: HashSet<String> = if has_local_default && !raw_fallback.is_empty() {
            Self::run_git(repo_root_ref, &["branch", "--merged", &default_branch])
                .unwrap_or_default()
                .lines()
                .map(|l| l.trim().trim_start_matches(['*', '+']).trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        } else {
            HashSet::new()
        };

        let mut snapshots = Vec::new();
        for line in raw_fallback.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.splitn(7, '\x1f').collect();
            if parts.len() < 7 {
                continue;
            }
            let name = parts[0].trim().to_string();
            if name.is_empty() {
                continue;
            }
            let full_sha = parts[1].trim().to_string();
            let short_sha = parts[2].trim().to_string();
            let upstream_track = parts[3].trim();
            let author = parts[4].trim().to_string();
            let relative_date = parts[5].trim().to_string();
            let subject = parts[6].trim().to_string();

            let is_remote_gone = upstream_track == "[gone]" || upstream_track.contains(": gone]");
            let is_merged =
                name != default_branch && name != "master" && merged_set.contains(&name);

            snapshots.push(LocalBranchSnapshot {
                name,
                full_sha,
                short_sha,
                is_remote_gone,
                is_merged,
                author,
                relative_date,
                subject,
            });
        }

        Self::build_context_from_snapshots(default_branch, snapshots, query_error)
    }

    /// Splits the orphan check into its two independent components (merged into the default
    /// branch vs. upstream deleted) via O(1) lookup on `RepoOrphanContext`.
    pub fn branch_status_flags(
        short_branch: &str,
        context: &RepoOrphanContext,
    ) -> (bool, bool) {
        if let Some(&idx) = context.branch_index.get(short_branch) {
            let b = &context.branches[idx];
            (b.is_merged, b.is_remote_gone)
        } else {
            (false, false)
        }
    }

    /// Checks if a branch is merged into the default branch or marked as `[gone]` in upstream,
    /// using a `RepoOrphanContext` precomputed once per repository instead of shelling out to
    /// git again for every worktree.
    pub fn check_orphan_status(
        branch_ref: &str,
        context: &RepoOrphanContext,
    ) -> (bool, Option<String>) {
        let short_branch = branch_ref.replace("refs/heads/", "");
        let (is_merged, is_remote_gone) = Self::branch_status_flags(&short_branch, context);

        if is_remote_gone {
            return (true, Some("Upstream remote branch was deleted".to_string()));
        }
        if is_merged {
            return (true, Some(format!("Merged into {}", context.default_branch)));
        }

        (false, None)
    }

    /// Lists every local branch in a repository — regardless of whether it has a worktree — with
    /// merged/gone/current/default/checked-out status, for the branch cleaner.
    pub fn list_local_branches_with_status<P: AsRef<Path>>(
        repo_path: P,
    ) -> Result<Vec<BranchStatusEntry>, String> {
        let repo_root = repo_path.as_ref();
        let raw_wt = Self::run_git(repo_root, &["worktree", "list", "--porcelain"])?;
        let worktrees = Self::parse_worktree_porcelain(&raw_wt);
        let context = Self::build_repo_orphan_context(repo_root);
        Self::list_local_branches_with_context(repo_root, &context, &worktrees)
    }

    /// Builds repository-level branch metadata purely in memory from an already-computed
    /// `RepoOrphanContext` and parsed `worktrees` slice (zero additional Git subprocesses).
    pub fn list_local_branches_with_context<P: AsRef<Path>>(
        repo_path: P,
        context: &RepoOrphanContext,
        worktrees: &[WorktreeEntry],
    ) -> Result<Vec<BranchStatusEntry>, String> {
        if let Some(ref err) = context.branch_query_error {
            return Err(err.clone());
        }
        let repo_root = repo_path.as_ref();
        let repo_path_str = repo_root.to_string_lossy().to_string();

        let mut branch_to_worktree: HashMap<String, String> = HashMap::new();
        for wt in worktrees {
            if let Some(b) = &wt.branch {
                branch_to_worktree.insert(b.replace("refs/heads/", ""), wt.path.clone());
            }
        }

        let current_branch = worktrees
            .first()
            .and_then(|wt| wt.branch.as_ref().map(|b| b.replace("refs/heads/", "")))
            .or_else(|| {
                if worktrees.is_empty() {
                    Self::resolve_common_git_dir(repo_root)
                        .and_then(|dir| Self::read_symref_from_git_dir(&dir, "HEAD"))
                        .map(|r| r.replace("refs/heads/", ""))
                } else {
                    None
                }
            });

        let mut entries = Vec::with_capacity(context.branches.len());
        for b in &context.branches {
            let checked_out_worktree_path = branch_to_worktree.get(&b.name).cloned();
            entries.push(BranchStatusEntry {
                repo_path: repo_path_str.clone(),
                is_current: current_branch.as_deref() == Some(b.name.as_str()),
                is_default: b.name == context.default_branch || b.name == "master",
                is_merged: b.is_merged,
                is_remote_gone: b.is_remote_gone,
                is_checked_out: checked_out_worktree_path.is_some(),
                checked_out_worktree_path,
                last_commit_sha: if b.short_sha.is_empty() {
                    None
                } else {
                    Some(b.short_sha.clone())
                },
                last_commit_message: Some(b.subject.clone()),
                name: b.name.clone(),
            });
        }

        Ok(entries)
    }

    /// Deletes a local branch. Uses `-d` (git's own safety net: refuses if the branch is not
    /// merged into the current branch) unless `force` is set, which uses `-D`. Strips any
    /// disambiguation prefixes (`heads/` or `refs/heads/`) defensively so git branch does not fail.
    pub fn delete_branch<P: AsRef<Path>>(
        repo_path: P,
        branch_name: &str,
        force: bool,
    ) -> Result<(), String> {
        let clean_branch_name = branch_name
            .trim()
            .strip_prefix("refs/heads/")
            .or_else(|| branch_name.trim().strip_prefix("heads/"))
            .unwrap_or_else(|| branch_name.trim());
        let flag = if force { "-D" } else { "-d" };
        Self::run_git(repo_path, &["branch", flag, clean_branch_name])?;
        Ok(())
    }

    fn get_default_branch_from_git_dir(
        common_dir: &Path,
        packed_refs: Option<&str>,
    ) -> Option<String> {
        if let Some(target) = Self::read_symref_from_git_dir(common_dir, "refs/remotes/origin/HEAD")
        {
            if let Some(short) = target.strip_prefix("refs/remotes/origin/") {
                if !short.is_empty() {
                    return Some(short.to_string());
                }
            }
        }
        if Self::ref_exists_in_git_dir(common_dir, "refs/heads/main", packed_refs) {
            return Some("main".to_string());
        }
        if Self::ref_exists_in_git_dir(common_dir, "refs/heads/master", packed_refs) {
            return Some("master".to_string());
        }
        None
    }

    /// Identifies the default branch (main/master), using direct `.git` inspection first to avoid
    /// spawning Git subprocesses when standard loose/packed refs are available.
    pub fn get_default_branch<P: AsRef<Path>>(repo_root: P) -> Option<String> {
        let root_ref = repo_root.as_ref();
        if let Some(common_dir) = Self::resolve_common_git_dir(root_ref) {
            let packed = std::fs::read_to_string(common_dir.join("packed-refs")).ok();
            return Self::get_default_branch_from_git_dir(&common_dir, packed.as_deref());
        }

        if let Ok(symbolic) =
            Self::run_git(root_ref, &["symbolic-ref", "refs/remotes/origin/HEAD"])
        {
            return Some(symbolic.trim().replace("refs/remotes/origin/", ""));
        }
        if let Ok(branches) = Self::run_git(root_ref, &["branch", "--list", "main", "master"]) {
            let mut has_main = false;
            let mut has_master = false;
            for line in branches.lines() {
                let cleaned = line.trim().trim_start_matches(['*', '+']).trim();
                if cleaned == "main" {
                    has_main = true;
                } else if cleaned == "master" {
                    has_master = true;
                }
            }
            if has_main {
                return Some("main".to_string());
            }
            if has_master {
                return Some("master".to_string());
            }
        }
        None
    }

    /// Resolves the direct executable path for standard IDEs on Windows.
    #[cfg_attr(not(target_os = "windows"), allow(unused_variables))]
    pub fn resolve_gui_binary(id: &str) -> Option<PathBuf> {
        #[cfg(target_os = "windows")]
        {
            let local_app_data = std::env::var("LOCALAPPDATA").ok();
            let program_files = std::env::var("ProgramFiles").ok();
            let program_files_x86 = std::env::var("ProgramFiles(x86)").ok();

            match id {
                "vscode" | "code" => {
                    // 1. User setup
                    if let Some(ref la) = local_app_data {
                        let p = Path::new(la).join("Programs").join("Microsoft VS Code").join("Code.exe");
                        if p.exists() {
                            return Some(p);
                        }
                    }
                    // 2. System setup (64-bit)
                    if let Some(ref pf) = program_files {
                        let p = Path::new(pf).join("Microsoft VS Code").join("Code.exe");
                        if p.exists() {
                            return Some(p);
                        }
                    }
                    // 3. System setup (32-bit)
                    if let Some(ref pf86) = program_files_x86 {
                        let p = Path::new(pf86).join("Microsoft VS Code").join("Code.exe");
                        if p.exists() {
                            return Some(p);
                        }
                    }
                    // 4. VS Code Insiders
                    if let Some(ref la) = local_app_data {
                        let p = Path::new(la).join("Programs").join("Microsoft VS Code Insiders").join("Code - Insiders.exe");
                        if p.exists() {
                            return Some(p);
                        }
                    }
                    if let Some(ref pf) = program_files {
                        let p = Path::new(pf).join("Microsoft VS Code Insiders").join("Code - Insiders.exe");
                        if p.exists() {
                            return Some(p);
                        }
                    }
                    // 5. Inspect PATH entries in-process and check parent directory for Code.exe
                    if let Some(p) = Self::find_exe_from_path_bin("code", "Code.exe") {
                        return Some(p);
                    }
                }
                "antigravity" => {
                    if let Some(ref la) = local_app_data {
                        let p1 = Path::new(la).join("Programs").join("Antigravity").join("Antigravity.exe");
                        if p1.exists() {
                            return Some(p1);
                        }
                        let p2 = Path::new(la).join("Programs").join("Antigravity IDE").join("Antigravity.exe");
                        if p2.exists() {
                            return Some(p2);
                        }
                    }
                    if let Some(ref pf) = program_files {
                        let p1 = Path::new(pf).join("Antigravity").join("Antigravity.exe");
                        if p1.exists() {
                            return Some(p1);
                        }
                        let p2 = Path::new(pf).join("Antigravity IDE").join("Antigravity.exe");
                        if p2.exists() {
                            return Some(p2);
                        }
                    }
                    let p_direct = Path::new(r"C:\Program Files\Antigravity\Antigravity.exe");
                    if p_direct.exists() {
                        return Some(p_direct.to_path_buf());
                    }
                    if let Some(p) = Self::find_exe_from_path_bin("antigravity", "Antigravity.exe") {
                        return Some(p);
                    }
                }
                "cursor" => {
                    if let Some(ref la) = local_app_data {
                        let p = Path::new(la).join("Programs").join("cursor").join("Cursor.exe");
                        if p.exists() {
                            return Some(p);
                        }
                    }
                    if let Some(ref pf) = program_files {
                        let p = Path::new(pf).join("Cursor").join("Cursor.exe");
                        if p.exists() {
                            return Some(p);
                        }
                    }
                    if let Some(p) = Self::find_exe_from_path_bin("cursor", "Cursor.exe") {
                        return Some(p);
                    }
                }
                "windsurf" => {
                    if let Some(ref la) = local_app_data {
                        let p1 = Path::new(la).join("Programs").join("windsurf").join("Windsurf.exe");
                        if p1.exists() {
                            return Some(p1);
                        }
                        let p2 = Path::new(la).join("Programs").join("Windsurf").join("Windsurf.exe");
                        if p2.exists() {
                            return Some(p2);
                        }
                    }
                    if let Some(ref pf) = program_files {
                        let p = Path::new(pf).join("Windsurf").join("Windsurf.exe");
                        if p.exists() {
                            return Some(p);
                        }
                    }
                    if let Some(p) = Self::find_exe_from_path_bin("windsurf", "Windsurf.exe") {
                        return Some(p);
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// Resolves all matching executables in `PATH` purely via filesystem checks without spawning
    /// `where.exe` or `which` subprocesses.
    fn find_all_in_path(bin_name: &str) -> Vec<PathBuf> {
        let mut matches = Vec::new();
        let Some(path_var) = std::env::var_os("PATH") else {
            return matches;
        };

        #[cfg(target_os = "windows")]
        let candidates: Vec<String> = if bin_name.contains('.') {
            vec![bin_name.to_string()]
        } else {
            vec![
                format!("{}.exe", bin_name),
                format!("{}.cmd", bin_name),
                format!("{}.bat", bin_name),
                bin_name.to_string(),
            ]
        };

        #[cfg(not(target_os = "windows"))]
        let candidates: Vec<String> = vec![bin_name.to_string()];

        for dir in std::env::split_paths(&path_var) {
            for candidate in &candidates {
                let full = dir.join(candidate);
                if full.is_file() {
                    matches.push(full);
                }
            }
        }
        matches
    }

    /// Helper to find GUI executable from PATH bin entries (handles `bin/` scripts pointing to parent `.exe`).
    #[cfg(target_os = "windows")]
    fn find_exe_from_path_bin(bin_name: &str, target_exe_name: &str) -> Option<PathBuf> {
        for path_buf in Self::find_all_in_path(bin_name) {
            if path_buf
                .file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.eq_ignore_ascii_case(target_exe_name))
                .unwrap_or(false)
            {
                return Some(path_buf);
            }
            // Check if located inside a bin/ subdirectory
            if let Some(parent) = path_buf.parent() {
                if parent
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.eq_ignore_ascii_case("bin"))
                    .unwrap_or(false)
                {
                    if let Some(grandparent) = parent.parent() {
                        let candidate = grandparent.join(target_exe_name);
                        if candidate.exists() {
                            return Some(candidate);
                        }
                    }
                }
            }
        }
        None
    }

    /// Launches the selected IDE, editor, or explorer targeting the given path.
    pub fn open_in_editor(editor: &str, path: &str) -> Result<(), String> {
        let p = Path::new(path);
        if !p.exists() {
            return Err(format!("Target path does not exist: {}", path));
        }

        match editor {
            "explorer" => {
                open::that(path).map_err(|e| format!("Failed to open Explorer: {}", e))?;
                Ok(())
            }
            "vscode" | "code" => {
                if let Some(exe) = Self::resolve_gui_binary("vscode") {
                    Self::launch_detached_editor(&exe.to_string_lossy(), path)
                } else if Self::is_bin_available("code") {
                    Self::launch_detached_editor("code", path)
                } else {
                    Err("Visual Studio Code executable not found. Ensure VS Code is installed.".into())
                }
            }
            "antigravity" => {
                if let Some(exe) = Self::resolve_gui_binary("antigravity") {
                    Self::launch_detached_editor(&exe.to_string_lossy(), path)
                } else if Self::is_bin_available("antigravity") {
                    Self::launch_detached_editor("antigravity", path)
                } else {
                    Err("Antigravity IDE executable not found. Ensure Antigravity IDE is installed.".into())
                }
            }
            "cursor" => {
                if let Some(exe) = Self::resolve_gui_binary("cursor") {
                    Self::launch_detached_editor(&exe.to_string_lossy(), path)
                } else if Self::is_bin_available("cursor") {
                    Self::launch_detached_editor("cursor", path)
                } else {
                    Err("Cursor executable not found. Ensure Cursor is installed.".into())
                }
            }
            "windsurf" => {
                if let Some(exe) = Self::resolve_gui_binary("windsurf") {
                    Self::launch_detached_editor(&exe.to_string_lossy(), path)
                } else if Self::is_bin_available("windsurf") {
                    Self::launch_detached_editor("windsurf", path)
                } else {
                    Err("Windsurf executable not found. Ensure Windsurf is installed.".into())
                }
            }
            "wt" => Self::open_in_terminal("wt", path),
            unknown => Err(format!("Unsupported editor identifier: {}", unknown)),
        }
    }

    /// Launches the selected terminal or CLI targeting the given path.
    #[cfg_attr(not(target_os = "windows"), allow(unused_variables))]
    pub fn open_in_terminal(terminal: &str, path: &str) -> Result<(), String> {
        let p = Path::new(path);
        if !p.exists() {
            return Err(format!("Target path does not exist: {}", path));
        }

        #[cfg(target_os = "windows")]
        {
            match terminal {
                "wt" => {
                    if Self::is_bin_available("wt") {
                        let mut cmd = Command::new("wt");
                        cmd.args(&["-d", path]);
                        cmd.creation_flags(CREATE_NO_WINDOW);
                        cmd.spawn().map_err(|e| format!("Failed to launch Windows Terminal: {}", e))?;
                        Ok(())
                    } else {
                        Self::open_in_terminal("powershell", path)
                    }
                }
                "powershell" => {
                    let escaped_path = path.replace('\'', "''");
                    let mut cmd = Command::new("cmd");
                    cmd.args(&["/C", "start", "powershell", "-NoExit", "-Command", &format!("Set-Location -LiteralPath '{}'", escaped_path)]);
                    cmd.creation_flags(CREATE_NO_WINDOW);
                    cmd.spawn().map_err(|e| format!("Failed to launch PowerShell: {}", e))?;
                    Ok(())
                }
                "cmd" => {
                    let mut cmd = Command::new("cmd");
                    cmd.args(&["/C", "start", "cmd", "/K", &format!("cd /D \"{}\"", path)]);
                    cmd.creation_flags(CREATE_NO_WINDOW);
                    cmd.spawn().map_err(|e| format!("Failed to launch CMD: {}", e))?;
                    Ok(())
                }
                "git-bash" => {
                    let standard_path = Path::new(r"C:\Program Files\Git\git-bash.exe");
                    let user_path = std::env::var("LOCALAPPDATA")
                        .map(|la| Path::new(&la).join("Programs").join("Git").join("git-bash.exe"))
                        .unwrap_or_else(|_| PathBuf::from(""));

                    let bash_exe = if standard_path.exists() {
                        Some(standard_path.to_string_lossy().to_string())
                    } else if user_path.exists() {
                        Some(user_path.to_string_lossy().to_string())
                    } else if Self::is_bin_available("git-bash") {
                        Some("git-bash".to_string())
                    } else {
                        None
                    };

                    if let Some(exe) = bash_exe {
                        let mut cmd = Command::new("cmd");
                        cmd.args(&["/C", "start", "", &exe, &format!("--cd={}", path)]);
                        cmd.creation_flags(CREATE_NO_WINDOW);
                        cmd.spawn().map_err(|e| format!("Failed to launch Git Bash: {}", e))?;
                        Ok(())
                    } else {
                        Self::open_in_terminal("powershell", path)
                    }
                }
                "agy" => {
                    if Self::is_bin_available("agy") {
                        let mut cmd = Command::new("cmd");
                        cmd.args(&["/C", "start", "agy", path]);
                        cmd.creation_flags(CREATE_NO_WINDOW);
                        cmd.spawn().map_err(|e| format!("Failed to launch AGY CLI: {}", e))?;
                        Ok(())
                    } else {
                        Err("AGY CLI is not available in PATH.".into())
                    }
                }
                "none" => Ok(()),
                unknown => Err(format!("Unsupported terminal identifier: {}", unknown)),
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            Command::new("x-terminal-emulator").arg("-e").arg(path).spawn().map_err(|e| e.to_string())?;
            Ok(())
        }
    }

    fn launch_detached_editor(bin: &str, path: &str) -> Result<(), String> {
        #[cfg(target_os = "windows")]
        {
            // 1. Try spawning directly with CREATE_NO_WINDOW and detached Stdio (instantaneous for .exe GUI apps)
            let mut cmd = Command::new(bin);
            cmd.arg(path);
            cmd.stdin(Stdio::null());
            cmd.stdout(Stdio::null());
            cmd.stderr(Stdio::null());
            cmd.creation_flags(CREATE_NO_WINDOW);
            if cmd.spawn().is_ok() {
                return Ok(());
            }

            // 2. Fallback: spawn via cmd /C start if bin is a batch/shell script
            let mut fallback = Command::new("cmd");
            fallback.args(&["/C", "start", "", bin, path]);
            fallback.stdin(Stdio::null());
            fallback.stdout(Stdio::null());
            fallback.stderr(Stdio::null());
            fallback.creation_flags(CREATE_NO_WINDOW);
            fallback.spawn().map_err(|e| format!("Failed to launch {}: {}", bin, e))?;
            Ok(())
        }
        #[cfg(not(target_os = "windows"))]
        {
            Command::new(bin).arg(path).spawn().map_err(|e| format!("Failed to launch {}: {}", bin, e))?;
            Ok(())
        }
    }

    /// Checks if a binary command exists in the system PATH without spawning a subprocess.
    pub fn is_bin_available(bin: &str) -> bool {
        !Self::find_all_in_path(bin).is_empty()
    }

    /// Detects installed editors by probing executables and standard installation paths silently.
    /// Results are cached in process memory since installed IDEs rarely change within a session.
    pub fn detect_installed_editors() -> Vec<EditorInfo> {
        static EDITORS_CACHE: OnceLock<Vec<EditorInfo>> = OnceLock::new();
        EDITORS_CACHE
            .get_or_init(|| {
                let editors = vec![
                    ("vscode", "VS Code", "code", "code"),
                    ("antigravity", "Antigravity IDE", "antigravity", "bot"),
                    ("cursor", "Cursor", "cursor", "sparkles"),
                    ("windsurf", "Windsurf", "windsurf", "wind"),
                    ("explorer", "File Explorer", "explorer", "folder"),
                ];

                editors
                    .into_iter()
                    .map(|(id, name, bin, icon)| {
                        let available = if id == "explorer" {
                            true
                        } else {
                            Self::resolve_gui_binary(id).is_some() || Self::is_bin_available(bin)
                        };

                        EditorInfo {
                            id: id.to_string(),
                            name: name.to_string(),
                            is_available: available,
                            icon_name: icon.to_string(),
                        }
                    })
                    .collect()
            })
            .clone()
    }

    /// Lists all local and remote branches for a repository, marking locks from sibling worktrees.
    /// Uses a single `git for-each-ref` call across `refs/heads` and `refs/remotes` to halve
    /// subprocess overhead when opening branch-picker modals.
    pub fn list_branches_for_worktree<P: AsRef<Path>>(
        repo_path: P,
        worktree_path: &str,
    ) -> Result<WorktreeBranchesResponse, String> {
        let repo_root = repo_path.as_ref();

        // 1. Map all checked out branches across worktrees
        let raw_wt = Self::run_git(repo_root, &["worktree", "list", "--porcelain"])?;
        let worktrees = Self::parse_worktree_porcelain(&raw_wt);

        let mut branch_to_worktree: HashMap<String, String> = HashMap::new();
        let mut current_worktree_branch: Option<String> = None;

        for wt in &worktrees {
            if let Some(b) = &wt.branch {
                let short_b = b.replace("refs/heads/", "");
                branch_to_worktree.insert(short_b.clone(), wt.path.clone());
                if wt.path == worktree_path {
                    current_worktree_branch = Some(short_b);
                }
            }
        }

        // 2. Query both local and remote branches in one invocation
        let refs_raw = Self::run_git(
            repo_root,
            &[
                "for-each-ref",
                "--format=%(refname)%1f%(refname:lstrip=2)%1f%(objectname:short)%1f%(subject)",
                "refs/heads",
                "refs/remotes",
            ],
        )?;

        let mut branches = Vec::new();
        let mut local_names = HashSet::new();
        let mut pending_remotes: Vec<(String, String, Option<String>, Option<String>)> = Vec::new();

        for line in refs_raw.lines().filter(|l| !l.trim().is_empty()) {
            let parts: Vec<&str> = line.splitn(4, '\x1f').collect();
            if parts.len() < 4 {
                continue;
            }
            let full_ref = parts[0].trim();
            let stripped = parts[1].trim().to_string();
            let sha = Some(parts[2].trim().to_string()).filter(|s| !s.is_empty());
            let msg = Some(parts[3].trim().to_string());

            if full_ref.starts_with("refs/heads/") {
                let is_current = current_worktree_branch.as_deref() == Some(stripped.as_str());
                let locked_by = branch_to_worktree.get(&stripped).cloned();
                let is_locked = locked_by.is_some() && !is_current;
                local_names.insert(stripped.clone());

                branches.push(BranchEntry {
                    name: stripped.clone(),
                    short_name: stripped,
                    is_remote: false,
                    is_current,
                    is_locked_by_other: is_locked,
                    locked_worktree_path: if is_locked { locked_by } else { None },
                    last_commit_sha: sha,
                    last_commit_message: msg,
                });
            } else if full_ref.starts_with("refs/remotes/") {
                if stripped.contains("/HEAD") || full_ref.ends_with("/HEAD") {
                    continue;
                }
                let clean_name = stripped
                    .splitn(2, '/')
                    .nth(1)
                    .unwrap_or(&stripped)
                    .to_string();
                pending_remotes.push((stripped, clean_name, sha, msg));
            }
        }

        for (full_name, clean_name, sha, msg) in pending_remotes {
            if local_names.insert(clean_name.clone()) {
                branches.push(BranchEntry {
                    name: full_name,
                    short_name: clean_name,
                    is_remote: true,
                    is_current: false,
                    is_locked_by_other: false,
                    locked_worktree_path: None,
                    last_commit_sha: sha,
                    last_commit_message: msg,
                });
            }
        }

        Ok(WorktreeBranchesResponse {
            repo_path: repo_root.to_string_lossy().to_string(),
            worktree_path: worktree_path.to_string(),
            current_branch: current_worktree_branch,
            branches,
        })
    }

    /// Safely checks out a branch on an existing worktree after pre-flight dirty verification.
    pub fn checkout_worktree_branch(
        worktree_path: &str,
        target_branch: &str,
    ) -> Result<CheckoutBranchResult, String> {
        let wt_path = Path::new(worktree_path);
        if !wt_path.exists() {
            return Err(format!("Worktree path does not exist: {}", worktree_path));
        }

        // Pre-flight dirty check
        let (is_dirty, count) = Self::check_dirty_status(wt_path);
        if is_dirty {
            return Err(format!(
                "Cannot switch branch: {} uncommitted or modified files detected. Please stash or commit changes first.",
                count
            ));
        }

        // Run checkout
        let checkout_args = if target_branch.starts_with("origin/") {
            let local_name = target_branch.trim_start_matches("origin/");
            vec!["checkout", "-B", local_name, "--track", target_branch]
        } else {
            vec!["checkout", target_branch]
        };

        let output = Self::run_git(wt_path, &checkout_args)?;

        // Retrieve new HEAD SHA
        let head_sha = Self::run_git(wt_path, &["rev-parse", "--short", "HEAD"]).unwrap_or_default();

        Ok(CheckoutBranchResult {
            success: true,
            new_branch: target_branch.to_string(),
            head_sha,
            message: output,
            // Filled in by the command layer via WorktreeCleanerService::build_single_worktree_info;
            // GitService cannot call it directly without a circular dependency on that module.
            worktree_info: WorktreeEntry::default(),
        })
    }

    /// Detaches HEAD in the given worktree (freeing its branch) after pre-flight dirty verification.
    pub fn detach_worktree_head(worktree_path: &str) -> Result<(), String> {
        let wt_path = Path::new(worktree_path);
        if !wt_path.exists() {
            return Err(format!("Worktree path does not exist: {}", worktree_path));
        }

        let (is_dirty, count) = Self::check_dirty_status(wt_path);
        if is_dirty {
            return Err(format!(
                "Cannot detach HEAD: {} uncommitted or modified files detected. Please stash or commit changes first.",
                count
            ));
        }

        Self::run_git(wt_path, &["checkout", "--detach"]).map(|_| ())
    }

    /// Stashes uncommitted and untracked changes in the given worktree.
    pub fn stash_worktree<P: AsRef<Path>>(
        worktree_path: P,
        message: Option<&str>,
    ) -> Result<String, String> {
        let wt = worktree_path.as_ref();
        if !wt.exists() {
            return Err(format!("Worktree path does not exist: {}", wt.display()));
        }

        let custom_msg = message.unwrap_or("Stash before branch switch - Workspace Companion");
        Self::run_git(wt, &["stash", "push", "-u", "-m", custom_msg])
    }

    /// Discards all tracked modifications and untracked files in the given worktree.
    pub fn discard_worktree_changes<P: AsRef<Path>>(
        worktree_path: P,
    ) -> Result<String, String> {
        let wt = worktree_path.as_ref();
        if !wt.exists() {
            return Err(format!("Worktree path does not exist: {}", wt.display()));
        }

        let reset_out = Self::run_git(wt, &["reset", "--hard", "HEAD"])?;
        let clean_out = match Self::run_git(wt, &["clean", "-ffd"]) {
            Ok(out) => out,
            Err(e) => {
                if e.contains("warning: failed to remove") || e.contains("Permission denied") {
                    format!("Tracked changes reset, but some untracked files could not be removed (in use by another process):\n{}", e)
                } else {
                    return Err(e);
                }
            }
        };

        Ok(format!("{}\n{}", reset_out, clean_out).trim().to_string())
    }

    /// Unlocks a locked worktree in the repository.
    pub fn unlock_worktree<P: AsRef<Path>>(
        repo_path: P,
        worktree_path: &str,
    ) -> Result<String, String> {
        let repo = repo_path.as_ref();
        Self::run_git(repo, &["worktree", "unlock", worktree_path])
    }

    /// Generates a standardized sibling directory path for a new worktree.
    pub fn suggest_worktree_path<P: AsRef<Path>>(
        repo_path: P,
        branch_name: &str,
    ) -> Result<SuggestWorktreePathResult, String> {
        let repo_dir = repo_path.as_ref();
        let parent_dir = repo_dir.parent().ok_or("Cannot determine parent directory")?;
        let repo_name = repo_dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("repo");

        // Sanitize branch name: replace invalid path characters
        let sanitized_branch = branch_name
            .trim()
            .replace("refs/heads/", "")
            .replace("origin/", "")
            .replace('/', "-")
            .replace('\\', "-")
            .replace(':', "-")
            .replace(' ', "-");

        let base_name = if sanitized_branch.is_empty() {
            format!("{}-worktree", repo_name)
        } else {
            format!("{}-{}", repo_name, sanitized_branch)
        };

        let mut candidate = parent_dir.join(&base_name);
        let mut index = 1;

        while candidate.exists() {
            candidate = parent_dir.join(format!("{}-{}", base_name, index));
            index += 1;
        }

        Ok(SuggestWorktreePathResult {
            suggested_path: candidate.to_string_lossy().to_string(),
            already_exists: candidate.exists(),
        })
    }

    /// Whether `git worktree add` would refuse this target: an existing file, or a directory
    /// that is not empty. A missing or empty directory is a valid target.
    pub fn is_occupied_target(target: &Path) -> bool {
        if target.is_file() {
            return true;
        }
        std::fs::read_dir(target)
            .map(|mut entries| entries.next().is_some())
            .unwrap_or(false)
    }

    /// Creates a new worktree with either a new branch or an existing branch.
    pub fn create_worktree<P: AsRef<Path>>(
        repo_path: P,
        target_path: &str,
        base_branch: &str,
        new_branch_name: Option<&str>,
    ) -> Result<CreateWorktreeResult, String> {
        let repo_root = repo_path.as_ref();
        let target_dir = Path::new(target_path);

        if Self::is_occupied_target(target_dir) {
            return Err(format!(
                "Target path '{}' already exists and is not empty.",
                target_path
            ));
        }

        let branch_created = if let Some(new_branch) = new_branch_name {
            let clean_new_branch = new_branch.trim();
            if clean_new_branch.is_empty() {
                return Err("New branch name cannot be empty".to_string());
            }

            // Validate ref format
            Self::run_git(repo_root, &["check-ref-format", "--branch", clean_new_branch])
                .map_err(|_| format!("Invalid branch name format: '{}'", clean_new_branch))?;

            // Execute: git worktree add <target_path> -b <new_branch> <base_branch>
            Self::run_git(
                repo_root,
                &["worktree", "add", target_path, "-b", clean_new_branch, base_branch],
            )?;
            clean_new_branch.to_string()
        } else {
            // Checkout existing branch
            // Execute: git worktree add <target_path> <base_branch>
            Self::run_git(repo_root, &["worktree", "add", target_path, base_branch])?;
            base_branch.to_string()
        };

        Ok(CreateWorktreeResult {
            success: true,
            worktree_path: target_path.to_string(),
            branch_name: branch_created,
            message: format!("Successfully created worktree at '{}'", target_path),
            // Filled in by the command layer via WorktreeCleanerService::build_single_worktree_info;
            // GitService cannot call it directly without a circular dependency on that module.
            worktree_info: WorktreeEntry::default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_occupied_target() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing");
        assert!(!GitService::is_occupied_target(&missing));
        assert!(!GitService::is_occupied_target(dir.path()));

        let file = dir.path().join("file.txt");
        std::fs::write(&file, "x").unwrap();
        assert!(GitService::is_occupied_target(&file));
        assert!(GitService::is_occupied_target(dir.path()));
    }

    #[test]
    fn test_parse_worktree_porcelain() {
        let sample_output = r#"worktree C:/Repos/my-project
HEAD 53843e57f26f296317769533f81e3a105f234327
branch refs/heads/main

worktree C:/Repos/my-project-feature
HEAD 90fc88349216172671239533f81e3a105f239082
branch refs/heads/feat/new-ui
locked In progress

worktree C:/Repos/my-project-bare
bare
"#;

        let entries = GitService::parse_worktree_porcelain(sample_output);
        assert_eq!(entries.len(), 3);

        assert_eq!(entries[0].path, "C:/Repos/my-project");
        assert_eq!(entries[0].head, "53843e57f26f296317769533f81e3a105f234327");
        assert_eq!(entries[0].branch.as_deref(), Some("refs/heads/main"));
        assert!(!entries[0].bare);
        assert_eq!(entries[0].locked, None);

        assert_eq!(entries[1].path, "C:/Repos/my-project-feature");
        assert_eq!(entries[1].branch.as_deref(), Some("refs/heads/feat/new-ui"));
        assert_eq!(entries[1].locked.as_deref(), Some("In progress"));

        assert_eq!(entries[2].path, "C:/Repos/my-project-bare");
        assert!(entries[2].bare);
    }

    #[test]
    fn test_suggest_worktree_path_sanitization() {
        let res = GitService::suggest_worktree_path("C:/Repos/app", "feat/cool-feature").unwrap();
        assert!(res.suggested_path.contains("app-feat-cool-feature"));
    }

    #[test]
    fn test_detect_installed_editors() {
        let editors = GitService::detect_installed_editors();
        assert!(!editors.is_empty());
        // Explorer should always be available
        let explorer = editors.iter().find(|e| e.id == "explorer");
        assert!(explorer.is_some());
        assert!(explorer.unwrap().is_available);
    }

    #[test]
    fn test_resolve_gui_binary_explorer_or_invalid() {
        assert!(GitService::resolve_gui_binary("non_existent_editor_123").is_none());
    }

    #[test]
    fn test_build_command_env_and_security_guarantees() {
        let dir = tempfile::tempdir().expect("Failed to create temp dir");
        let cmd = GitService::build_command(dir.path(), &["status"]);

        let envs: std::collections::HashMap<_, _> = cmd.get_envs().collect();
        assert_eq!(
            envs.get(std::ffi::OsStr::new("GIT_TERMINAL_PROMPT")),
            Some(&Some(std::ffi::OsStr::new("0"))),
            "Contract violation: GIT_TERMINAL_PROMPT must be set to 0"
        );
        assert_eq!(
            envs.get(std::ffi::OsStr::new("GIT_OPTIONAL_LOCKS")),
            Some(&Some(std::ffi::OsStr::new("0"))),
            "Contract violation: GIT_OPTIONAL_LOCKS must be set to 0"
        );

        assert_eq!(
            cmd.get_current_dir(),
            Some(dir.path()),
            "Working directory must match the requested path"
        );

        #[cfg(target_os = "windows")]
        {
            let args: Vec<_> = cmd.get_args().collect();
            assert_eq!(args[0], "-c");
            assert_eq!(args[1], "core.longpaths=true");
            assert_eq!(args[2], "status");
        }
    }

    #[test]
    fn test_discard_worktree_changes_clean_discard_scenario_1() {
        let dir = tempfile::tempdir().expect("Failed to create temp dir");
        let path = dir.path();

        let run_cmd = |args: &[&str]| {
            let status = std::process::Command::new("git")
                .args(args)
                .current_dir(path)
                .status()
                .expect("Failed to execute git setup command");
            assert!(status.success(), "Git setup command failed: {:?}", args);
        };

        run_cmd(&["init"]);
        run_cmd(&["config", "user.email", "cleanroom-test@example.com"]);
        run_cmd(&["config", "user.name", "Cleanroom Tester"]);

        let tracked_file = path.join("tracked.txt");
        std::fs::write(&tracked_file, "initial tracked content\n").expect("Failed to write tracked file");
        run_cmd(&["add", "tracked.txt"]);
        run_cmd(&["commit", "-m", "Initial commit"]);

        // 1. Dirty tracked file
        std::fs::write(&tracked_file, "modified dirty content\n").expect("Failed to modify tracked file");

        // 2. Add untracked files & nested untracked directory
        let untracked_file = path.join("untracked_file.txt");
        std::fs::write(&untracked_file, "new untracked file\n").expect("Failed to create untracked file");

        let untracked_dir = path.join("untracked_nested_dir");
        std::fs::create_dir_all(&untracked_dir).expect("Failed to create nested dir");
        let nested_file = untracked_dir.join("nested.txt");
        std::fs::write(&nested_file, "nested untracked content\n").expect("Failed to create nested file");

        // Execute discard
        let result = GitService::discard_worktree_changes(path);
        assert!(
            result.is_ok(),
            "Contract Scenario 1: discard_worktree_changes must return Ok, got: {:?}",
            result.err()
        );

        // Assert tracked file is restored to initial content
        let restored_content = std::fs::read_to_string(&tracked_file).expect("Failed to read tracked file");
        assert_eq!(
            restored_content.trim(),
            "initial tracked content",
            "Tracked file must be restored to commit HEAD"
        );

        // Assert untracked files and directories are completely wiped out
        assert!(
            !untracked_file.exists(),
            "Contract Scenario 1: untracked file must be removed by git clean -ffd"
        );
        assert!(
            !untracked_dir.exists(),
            "Contract Scenario 1: untracked directory must be removed by git clean -ffd"
        );

        let status_output = std::process::Command::new("git")
            .args(&["status", "--porcelain"])
            .current_dir(path)
            .output()
            .expect("Failed to get git status");
        assert!(
            status_output.stdout.is_empty(),
            "Working tree must be completely clean after discard"
        );
    }

    #[test]
    fn test_get_batch_commit_info() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path();

        let run_cmd = |args: &[&str]| {
            let mut cmd = std::process::Command::new("git");
            cmd.args(args).current_dir(path);
            #[cfg(target_os = "windows")]
            cmd.creation_flags(CREATE_NO_WINDOW);
            cmd.output().expect("git command failed")
        };

        run_cmd(&["init"]);
        run_cmd(&["config", "user.name", "Test Author"]);
        run_cmd(&["config", "user.email", "test@example.com"]);
        run_cmd(&["config", "commit.gpgsign", "false"]);

        std::fs::write(path.join("file1.txt"), "hello").unwrap();
        run_cmd(&["add", "file1.txt"]);
        run_cmd(&["commit", "-m", "First commit message"]);

        let head1_out = run_cmd(&["rev-parse", "HEAD"]);
        let sha1 = String::from_utf8_lossy(&head1_out.stdout).trim().to_string();

        std::fs::write(path.join("file2.txt"), "world").unwrap();
        run_cmd(&["add", "file2.txt"]);
        run_cmd(&["commit", "-m", "Second commit message"]);

        let head2_out = run_cmd(&["rev-parse", "HEAD"]);
        let sha2 = String::from_utf8_lossy(&head2_out.stdout).trim().to_string();

        // 1. Batch query with both SHAs + duplicate + empty/invalid string
        let shas = [sha1.as_str(), sha2.as_str(), sha1.as_str(), "", "nonexistent"];
        let batch_map = GitService::get_batch_commit_info(path, &shas);

        assert_eq!(batch_map.len(), 2);

        let info1 = batch_map.get(&sha1).expect("sha1 should be present");
        assert_eq!(info1.0.as_deref(), Some("First commit message"));
        assert_eq!(info1.1.as_deref(), Some("Test Author"));
        assert!(info1.2.is_some());

        let info2 = batch_map.get(&sha2).expect("sha2 should be present");
        assert_eq!(info2.0.as_deref(), Some("Second commit message"));
        assert_eq!(info2.1.as_deref(), Some("Test Author"));
        assert!(info2.2.is_some());

        // 2. Batch query with empty list returns empty map safely
        let empty_map = GitService::get_batch_commit_info(path, &[]);
        assert!(empty_map.is_empty());
    }

    #[test]
    fn test_parse_for_each_ref_with_ahead_behind_flags_merged_and_gone() {
        let raw = concat!(
            "main\x1f1111111111111111111111111111111111111111\x1f1111111\x1f\x1f0 0\x1fAlice\x1f2 hours ago\x1ffeat: root\n",
            "feat/merged\x1f2222222222222222222222222222222222222222\x1f2222222\x1f\x1f0 3\x1fBob\x1f1 day ago\x1ffeat: landed\n",
            "feat/gone\x1f3333333333333333333333333333333333333333\x1f3333333\x1f[gone]\x1f2 1\x1fCarol\x1f3 days ago\x1fwip: upstream deleted\n",
            "feat/active\x1f4444444444444444444444444444444444444444\x1f4444444\x1f[ahead 1]\x1f1 0\x1fDan\x1f5 mins ago\x1ffeat: active work\n"
        );

        let snapshots = GitService::parse_for_each_ref_with_ahead_behind(raw, "main");
        assert_eq!(snapshots.len(), 4);

        // Default branch itself is never marked merged
        assert_eq!(snapshots[0].name, "main");
        assert!(!snapshots[0].is_merged);
        assert!(!snapshots[0].is_remote_gone);

        // 0 ahead of main -> merged
        assert_eq!(snapshots[1].name, "feat/merged");
        assert!(snapshots[1].is_merged);
        assert!(!snapshots[1].is_remote_gone);

        // [gone] track -> remote gone, 2 ahead -> not merged
        assert_eq!(snapshots[2].name, "feat/gone");
        assert!(!snapshots[2].is_merged);
        assert!(snapshots[2].is_remote_gone);

        // 1 ahead -> neither merged nor gone
        assert_eq!(snapshots[3].name, "feat/active");
        assert!(!snapshots[3].is_merged);
        assert!(!snapshots[3].is_remote_gone);
        assert_eq!(snapshots[3].subject, "feat: active work");
    }

    #[test]
    fn test_resolve_common_git_dir_handles_linked_worktree_and_origin_head() {
        let temp = tempfile::tempdir().unwrap();
        let main_repo = temp.path().join("main-repo");
        let git_dir = main_repo.join(".git");
        std::fs::create_dir_all(git_dir.join("refs/remotes/origin")).unwrap();
        std::fs::create_dir_all(git_dir.join("worktrees/wt-1")).unwrap();
        std::fs::write(
            git_dir.join("refs/remotes/origin/HEAD"),
            "ref: refs/remotes/origin/develop\n",
        )
        .unwrap();
        std::fs::write(git_dir.join("worktrees/wt-1/commondir"), "../..\n").unwrap();

        let linked_wt = temp.path().join("linked-wt");
        std::fs::create_dir_all(&linked_wt).unwrap();
        std::fs::write(
            linked_wt.join(".git"),
            format!("gitdir: {}\n", git_dir.join("worktrees/wt-1").display()),
        )
        .unwrap();

        assert_eq!(
            GitService::get_default_branch(&main_repo).as_deref(),
            Some("develop")
        );
        assert_eq!(
            GitService::get_default_branch(&linked_wt).as_deref(),
            Some("develop")
        );
    }
}

