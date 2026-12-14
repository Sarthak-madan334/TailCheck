//! Bounded, read-only access to Git object data for revision comparisons.

use std::{
    env,
    io::Read,
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};
use wait_timeout::ChildExt;

const GIT_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_GIT_OUTPUT: usize = 4 * 1024 * 1024;

#[derive(Debug)]
pub struct Repository {
    pub root: PathBuf,
    pub is_shallow: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ChangedFile {
    pub status: String,
    pub old_path: Option<String>,
    pub path: String,
}

#[derive(Debug)]
pub enum GitError {
    Io(String),
    InvalidRepository(String),
    InvalidRevision(String),
    ShallowHistory(String),
    CommandFailed(String),
    TimedOut,
    OutputLimit,
    InvalidPath(String),
}

impl std::fmt::Display for GitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(message)
            | Self::InvalidRepository(message)
            | Self::InvalidRevision(message)
            | Self::ShallowHistory(message)
            | Self::CommandFailed(message)
            | Self::InvalidPath(message) => f.write_str(message),
            Self::TimedOut => f.write_str("Git operation exceeded the 10 second limit"),
            Self::OutputLimit => f.write_str("Git output exceeded the configured size limit"),
        }
    }
}

impl std::error::Error for GitError {}

fn escaped_path(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .chars()
        .flat_map(char::escape_default)
        .collect()
}

fn run_git(root: &Path, args: &[&str], limit: usize) -> Result<Vec<u8>, GitError> {
    let mut command = Command::new("git");
    command
        .current_dir(root)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .env_clear()
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env(
            "GIT_CONFIG_GLOBAL",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
        )
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0");
    if let Some(path) = env::var_os("PATH") {
        command.env("PATH", path);
    }
    if let Some(system_root) = env::var_os("SYSTEMROOT") {
        command.env("SYSTEMROOT", system_root);
    }

    let mut child = command
        .spawn()
        .map_err(|error| GitError::Io(format!("could not start Git: {error}")))?;
    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| GitError::Io("Git stdout was not captured".into()))?;
    let (sender, receiver) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let result = stdout
            .by_ref()
            .take(limit.saturating_add(1) as u64)
            .read_to_end(&mut bytes)
            .map(|_| bytes);
        let _ = sender.send(result);
    });

    let status = match child
        .wait_timeout(GIT_TIMEOUT)
        .map_err(|error| GitError::Io(format!("could not wait for Git: {error}")))?
    {
        Some(status) => status,
        None => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(GitError::TimedOut);
        }
    };
    let output = receiver
        .recv_timeout(Duration::from_secs(1))
        .map_err(|_| GitError::Io("could not collect bounded Git output".into()))?
        .map_err(|error| GitError::Io(format!("could not read Git output: {error}")))?;
    if output.len() > limit {
        return Err(GitError::OutputLimit);
    }
    if !status.success() {
        return Err(GitError::CommandFailed(format!(
            "Git command failed: git {}",
            args.first().copied().unwrap_or("<unknown>")
        )));
    }
    Ok(output)
}

impl Repository {
    pub fn discover(path: &Path) -> Result<Self, GitError> {
        let path = path.canonicalize().map_err(|error| {
            GitError::InvalidRepository(format!("cannot open repository path: {error}"))
        })?;
        let root_bytes = run_git(&path, &["rev-parse", "--show-toplevel"], 16 * 1024)?;
        let root_text = std::str::from_utf8(&root_bytes)
            .map_err(|_| {
                GitError::InvalidRepository("Git returned a non-UTF-8 repository path".into())
            })?
            .trim_end();
        let root = PathBuf::from(root_text).canonicalize().map_err(|error| {
            GitError::InvalidRepository(format!("cannot resolve repository root: {error}"))
        })?;
        let shallow = run_git(&root, &["rev-parse", "--is-shallow-repository"], 32)?;
        Ok(Self {
            root,
            is_shallow: std::str::from_utf8(&shallow).is_ok_and(|value| value.trim() == "true"),
        })
    }

    pub fn resolve_revision(&self, revision: &str) -> Result<String, GitError> {
        if revision.is_empty() || revision.len() > 256 || revision.contains('\0') {
            return Err(GitError::InvalidRevision(
                "revision must contain 1 to 256 characters".into(),
            ));
        }
        let spec = format!("{revision}^{{commit}}");
        let bytes = match run_git(
            &self.root,
            &["rev-parse", "--verify", "--end-of-options", &spec],
            256,
        ) {
            Ok(bytes) => bytes,
            Err(error @ (GitError::TimedOut | GitError::OutputLimit | GitError::Io(_))) => {
                return Err(error);
            }
            Err(_) => {
                return Err(GitError::InvalidRevision(format!(
                    "revision {revision:?} does not resolve to a commit"
                )));
            }
        };
        let hash = std::str::from_utf8(&bytes)
            .map_err(|_| GitError::InvalidRevision("Git returned an invalid commit hash".into()))?
            .trim()
            .to_ascii_lowercase();
        if !matches!(hash.len(), 40 | 64) || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(GitError::InvalidRevision(
                "Git returned an invalid commit hash".into(),
            ));
        }
        Ok(hash)
    }

    pub fn merge_base(&self, base: &str, head: &str) -> Result<String, GitError> {
        match run_git(&self.root, &["merge-base", base, head], 256) {
            Ok(bytes) => String::from_utf8(bytes)
                .ok()
                .map(|hash| hash.trim().to_ascii_lowercase())
                .filter(|hash| {
                    matches!(hash.len(), 40 | 64)
                        && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
                })
                .ok_or_else(|| {
                    GitError::InvalidRevision("Git returned an invalid merge-base hash".into())
                }),
            Err(error @ (GitError::TimedOut | GitError::OutputLimit | GitError::Io(_))) => {
                Err(error)
            }
            Err(_) if self.is_shallow => Err(GitError::ShallowHistory(
                "merge base is unavailable in this shallow clone".into(),
            )),
            Err(_) => Err(GitError::InvalidRevision(
                "the selected revisions have no available merge base".into(),
            )),
        }
    }

    pub fn read_blob(
        &self,
        commit: &str,
        relative_path: &Path,
        limit: usize,
    ) -> Result<Vec<u8>, GitError> {
        let path_text = validate_relative_path(relative_path)?;
        let object = format!("{commit}:{path_text}");
        run_git(&self.root, &["cat-file", "blob", &object], limit)
    }

    pub fn changed_files(&self, base: &str, head: &str) -> Result<Vec<ChangedFile>, GitError> {
        let bytes = run_git(
            &self.root,
            &[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--name-status",
                "-z",
                "--find-renames=50%",
                base,
                head,
                "--",
            ],
            MAX_GIT_OUTPUT,
        )?;
        parse_name_status(&bytes)
    }
}

pub fn validate_relative_path(path: &Path) -> Result<String, GitError> {
    // Git tree paths always use `/`, while `Path` interprets separators using
    // the host platform. Normalize first so Windows-style traversal is also
    // rejected when this code runs on Unix (and vice versa).
    let raw = path
        .to_str()
        .ok_or_else(|| GitError::InvalidPath("configuration path must be valid UTF-8".into()))?;
    let text = raw.replace('\\', "/");
    if text.is_empty() || text.starts_with('/') {
        return Err(GitError::InvalidPath(
            "configuration path must be repository-relative".into(),
        ));
    }
    let normalized = Path::new(&text);
    if normalized.components().next().is_none()
        || normalized
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(GitError::InvalidPath(
            "configuration path may not contain `.` or `..` path components".into(),
        ));
    }
    if text.len() > 512 || text.contains(':') || text.contains('\0') {
        return Err(GitError::InvalidPath(
            "configuration path is too long or contains a forbidden character".into(),
        ));
    }
    Ok(text)
}

fn parse_name_status(bytes: &[u8]) -> Result<Vec<ChangedFile>, GitError> {
    let fields = bytes.split(|byte| *byte == 0).collect::<Vec<_>>();
    let mut result = Vec::new();
    let mut index = 0;
    while index < fields.len() && !fields[index].is_empty() {
        let status = std::str::from_utf8(fields[index])
            .map_err(|_| {
                GitError::CommandFailed("Git returned an invalid name-status record".into())
            })?
            .to_owned();
        index += 1;
        if status.starts_with('R') || status.starts_with('C') {
            let old = fields
                .get(index)
                .ok_or_else(|| GitError::CommandFailed("truncated rename record".into()))?;
            let new = fields
                .get(index + 1)
                .ok_or_else(|| GitError::CommandFailed("truncated rename record".into()))?;
            result.push(ChangedFile {
                status,
                old_path: Some(escaped_path(old)),
                path: escaped_path(new),
            });
            index += 2;
        } else {
            let path = fields
                .get(index)
                .ok_or_else(|| GitError::CommandFailed("truncated file change record".into()))?;
            let old_path = status.starts_with('D').then(|| escaped_path(path));
            result.push(ChangedFile {
                status,
                old_path,
                path: escaped_path(path),
            });
            index += 1;
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_paths_that_escape_the_repository() {
        for unsafe_path in [
            "",
            "../secret.toml",
            "..\\secret.toml",
            "folder/../secret.toml",
            "folder\\..\\secret.toml",
            ".",
            "/tmp/secret.toml",
            "\\\\server\\share\\secret.toml",
            "C:\\secret.toml",
            "folder/name:stream.toml",
            "folder\0name.toml",
        ] {
            assert!(
                validate_relative_path(Path::new(unsafe_path)).is_err(),
                "accepted unsafe path: {unsafe_path:?}"
            );
        }
        assert!(validate_relative_path(Path::new(&format!("{}.toml", "x".repeat(509)))).is_err());
        assert_eq!(
            validate_relative_path(Path::new("configs\\tailcheck.toml")).unwrap(),
            "configs/tailcheck.toml"
        );
        assert_eq!(
            validate_relative_path(Path::new("configs/tailcheck.toml")).unwrap(),
            "configs/tailcheck.toml"
        );
    }

    #[test]
    fn parses_added_deleted_and_renamed_paths_with_spaces() {
        let records = b"A\0new file.toml\0D\0gone.toml\0R100\0old name.toml\0new name.toml\0";
        let parsed = parse_name_status(records).unwrap();
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].path, "new file.toml");
        assert_eq!(parsed[1].old_path.as_deref(), Some("gone.toml"));
        assert_eq!(parsed[2].old_path.as_deref(), Some("old name.toml"));
        assert_eq!(parsed[2].path, "new name.toml");
    }

    #[test]
    fn reads_committed_blobs_without_using_the_worktree() {
        use std::{
            fs,
            process::Command,
            sync::atomic::{AtomicU64, Ordering},
        };
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "tailcheck-git-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            let output = Command::new("git")
                .current_dir(&dir)
                .args(args)
                .output()
                .unwrap();
            assert!(output.status.success(), "git {} failed", args.join(" "));
        };
        {
            git(&["init", "--quiet"]);
            git(&["config", "user.name", "TailCheck Test"]);
            git(&["config", "user.email", "tailcheck@example.invalid"]);
            fs::write(dir.join("tailcheck.toml"), b"first snapshot\n").unwrap();
            git(&["add", "--", "tailcheck.toml"]);
            git(&["commit", "--quiet", "-m", "base"]);
            let repo = Repository::discover(&dir).unwrap();
            let base = repo.resolve_revision("HEAD").unwrap();
            assert!(repo.resolve_revision("--help").is_err());
            fs::write(dir.join("tailcheck.toml"), b"second snapshot\n").unwrap();
            fs::write(dir.join("untracked file"), b"must not be read\n").unwrap();
            git(&["add", "--", "tailcheck.toml"]);
            git(&["commit", "--quiet", "-m", "head"]);
            let head = repo.resolve_revision("HEAD").unwrap();
            assert_eq!(
                repo.read_blob(&base, Path::new("tailcheck.toml"), 1024)
                    .unwrap(),
                b"first snapshot\n"
            );
            let changes = repo.changed_files(&base, &head).unwrap();
            assert_eq!(changes.len(), 1);
            assert_eq!(changes[0].path, "tailcheck.toml");
        }
        let _ = fs::remove_dir_all(&dir);
    }
}
