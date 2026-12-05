use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::{Command, Stdio};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GhAccount {
    pub username: String,
    pub active: bool,
    pub host: String,
}

pub struct GhService;

impl GhService {
    /// Builds a Command for `gh` without popping up a console window on Windows.
    pub fn build_command(args: &[&str]) -> Command {
        let mut cmd = Command::new("gh");
        cmd.args(args);
        cmd.stdin(Stdio::null());

        #[cfg(target_os = "windows")]
        {
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        cmd
    }

    /// Candidate locations for GitHub CLI's local `hosts.yml` configuration file.
    fn hosts_config_candidates() -> Vec<PathBuf> {
        let mut paths = Vec::new();
        if let Ok(custom_dir) = std::env::var("GH_CONFIG_DIR") {
            let trimmed = custom_dir.trim();
            if !trimmed.is_empty() {
                return vec![PathBuf::from(trimmed).join("hosts.yml")];
            }
        }
        #[cfg(target_os = "windows")]
        {
            if let Ok(appdata) = std::env::var("APPDATA") {
                paths.push(PathBuf::from(appdata).join("GitHub CLI").join("hosts.yml"));
            }
            if let Ok(profile) = std::env::var("USERPROFILE") {
                paths.push(
                    PathBuf::from(profile)
                        .join(".config")
                        .join("gh")
                        .join("hosts.yml"),
                );
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
                paths.push(PathBuf::from(xdg).join("gh").join("hosts.yml"));
            }
            if let Ok(home) = std::env::var("HOME") {
                paths.push(
                    PathBuf::from(home)
                        .join(".config")
                        .join("gh")
                        .join("hosts.yml"),
                );
            }
        }
        paths
    }

    /// Parses GitHub CLI's `hosts.yml` text directly, extracting only hostnames, account usernames,
    /// and the active `user` key while ignoring all credential or protocol fields.
    pub fn parse_hosts_yml(content: &str) -> Vec<GhAccount> {
        let mut accounts = Vec::new();
        let mut current_host: Option<String> = None;
        let mut active_user: Option<String> = None;
        let mut host_users: Vec<String> = Vec::new();
        let mut users_block_indent: Option<usize> = None;
        let mut user_entry_indent: Option<usize> = None;

        let flush_host = |accounts: &mut Vec<GhAccount>,
                          host: &mut Option<String>,
                          active: &mut Option<String>,
                          users: &mut Vec<String>| {
            let Some(host_name) = host.take() else {
                active.take();
                users.clear();
                return;
            };
            let active_name = active.take();
            if users.is_empty() {
                if let Some(single_user) = active_name {
                    accounts.push(GhAccount {
                        username: single_user,
                        active: true,
                        host: host_name,
                    });
                }
            } else {
                let mut seen_active = false;
                for username in users.drain(..) {
                    let is_active = active_name.as_deref() == Some(username.as_str());
                    if is_active {
                        seen_active = true;
                    }
                    if !accounts
                        .iter()
                        .any(|a| a.host == host_name && a.username == username)
                    {
                        accounts.push(GhAccount {
                            username,
                            active: is_active,
                            host: host_name.clone(),
                        });
                    }
                }
                if !seen_active {
                    if let Some(extra_active) = active_name {
                        accounts.push(GhAccount {
                            username: extra_active,
                            active: true,
                            host: host_name,
                        });
                    }
                }
            }
        };

        for raw_line in content.lines() {
            let without_comment = match raw_line.find('#') {
                Some(0) => "",
                Some(idx) => {
                    let bytes = raw_line.as_bytes();
                    if bytes[idx - 1].is_ascii_whitespace() {
                        &raw_line[..idx]
                    } else {
                        raw_line
                    }
                }
                None => raw_line,
            };
            let trimmed = without_comment.trim();
            if trimmed.is_empty() || trimmed == "---" {
                continue;
            }

            let indent = without_comment.len() - without_comment.trim_start().len();

            // Top-level hostname key (e.g. `github.com:`)
            if indent == 0 {
                if let Some(host_raw) = trimmed.strip_suffix(':') {
                    flush_host(
                        &mut accounts,
                        &mut current_host,
                        &mut active_user,
                        &mut host_users,
                    );
                    let clean_host = host_raw.trim().trim_matches(['"', '\'']).to_string();
                    if !clean_host.is_empty() {
                        current_host = Some(clean_host);
                    }
                    users_block_indent = None;
                    user_entry_indent = None;
                }
                continue;
            }

            if current_host.is_none() {
                continue;
            }

            // Leaving the `users:` block when indentation drops back to or above `users:` level
            if let Some(u_indent) = users_block_indent {
                if indent <= u_indent {
                    users_block_indent = None;
                    user_entry_indent = None;
                }
            }

            if let Some(u_indent) = users_block_indent {
                // Direct child keys under `users:` are usernames; deeper nested keys are ignored
                let target_indent = *user_entry_indent.get_or_insert(indent);
                if indent == target_indent && indent > u_indent {
                    if let Some((key, _)) = trimmed.split_once(':') {
                        let clean_user = key.trim().trim_matches(['"', '\'']).to_string();
                        if !clean_user.is_empty() && !host_users.contains(&clean_user) {
                            host_users.push(clean_user);
                        }
                    }
                }
                continue;
            }

            // Host-level properties (`users:` or `user: <active>`)
            if trimmed == "users:" || trimmed.starts_with("users: ") {
                if !trimmed.ends_with("{}") {
                    users_block_indent = Some(indent);
                    user_entry_indent = None;
                }
            } else if let Some(rest) = trimmed.strip_prefix("user:") {
                let val = rest.trim().trim_matches(['"', '\'']).to_string();
                if !val.is_empty() {
                    active_user = Some(val);
                }
            }
        }

        flush_host(
            &mut accounts,
            &mut current_host,
            &mut active_user,
            &mut host_users,
        );

        accounts
    }

    /// Queries GitHub CLI auth status, reading local `hosts.yml` first (< 1 ms, zero network I/O)
    /// and falling back to `gh auth status` only when no local host config is found.
    pub fn get_accounts() -> Result<Vec<GhAccount>, String> {
        for candidate in Self::hosts_config_candidates() {
            if candidate.is_file() {
                if let Ok(content) = std::fs::read_to_string(&candidate) {
                    let parsed = Self::parse_hosts_yml(&content);
                    if !parsed.is_empty() {
                        return Ok(parsed);
                    }
                }
            }
        }

        let mut cmd = Self::build_command(&["auth", "status"]);
        let output = cmd
            .output()
            .map_err(|e| format!("Failed to execute 'gh auth status': {}", e))?;

        // Note: gh outputs auth status info to stderr in many versions
        let combined_output = format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );

        let mut accounts = Vec::new();
        let mut current_host = "github.com".to_string();

        for line in combined_output.lines() {
            let line = line.trim();
            if line.contains("Logged in to") {
                if let Some(host) = line.split("account").next() {
                    let h = host.replace("Logged in to", "").trim().to_string();
                    if !h.is_empty() {
                        current_host = h;
                    }
                }
            }

            if line.contains("account") {
                let parts: Vec<&str> = line.split_whitespace().collect();
                for (i, &part) in parts.iter().enumerate() {
                    if part == "account" && i + 1 < parts.len() {
                        let username = parts[i + 1]
                            .trim_matches(|c| c == '(' || c == ')' || c == ':')
                            .to_string();
                        let is_active =
                            line.starts_with('✓') || line.contains("Active account: true");

                        if !accounts.iter().any(|a: &GhAccount| a.username == username) {
                            accounts.push(GhAccount {
                                username,
                                active: is_active,
                                host: current_host.clone(),
                            });
                        }
                    }
                }
            }
        }

        Ok(accounts)
    }

    /// Switches the active GitHub CLI account using `gh auth switch --user <username>`.
    pub fn switch_account(username: &str) -> Result<String, String> {
        let mut cmd = Self::build_command(&[
            "auth",
            "switch",
            "-u",
            username,
            "--hostname",
            "github.com",
        ]);
        let output = cmd
            .output()
            .map_err(|e| format!("Failed to execute 'gh auth switch': {}", e))?;

        if output.status.success() {
            Ok(format!("Switched to GitHub account {}", username))
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            Err(if stderr.is_empty() {
                format!("Failed to switch to user {}", username)
            } else {
                stderr
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_multi_account_hosts_yml_ignoring_nested_properties() {
        let sample = r#"
github.com:
    git_protocol: https
    users:
        alice-dev:
            git_protocol: ssh
        bob-work: {}
    user: bob-work
"#;
        let accounts = GhService::parse_hosts_yml(sample);
        assert_eq!(
            accounts,
            vec![
                GhAccount {
                    username: "alice-dev".to_string(),
                    active: false,
                    host: "github.com".to_string(),
                },
                GhAccount {
                    username: "bob-work".to_string(),
                    active: true,
                    host: "github.com".to_string(),
                },
            ]
        );
    }

    #[test]
    fn parses_legacy_single_user_and_multiple_hosts() {
        let sample = r#"
github.com:
    user: solo-user
    git_protocol: https
ghe.corp.internal:
    users:
        corp-user:
    user: corp-user
"#;
        let accounts = GhService::parse_hosts_yml(sample);
        assert_eq!(accounts.len(), 2);
        assert_eq!(accounts[0].username, "solo-user");
        assert!(accounts[0].active);
        assert_eq!(accounts[0].host, "github.com");
        assert_eq!(accounts[1].username, "corp-user");
        assert!(accounts[1].active);
        assert_eq!(accounts[1].host, "ghe.corp.internal");
    }

    #[test]
    fn parses_quoted_keys_inline_comments_and_extra_active_user_fallback() {
        let sample = r#"
# Top-level comment
"github.com": # inline host comment
    users:
        'first-user': # inline user comment
    user: "fallback-active" # active account absent from users map
"#;
        let accounts = GhService::parse_hosts_yml(sample);
        assert_eq!(
            accounts,
            vec![
                GhAccount {
                    username: "first-user".to_string(),
                    active: false,
                    host: "github.com".to_string(),
                },
                GhAccount {
                    username: "fallback-active".to_string(),
                    active: true,
                    host: "github.com".to_string(),
                },
            ]
        );
    }
}
