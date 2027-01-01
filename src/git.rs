//! Runs the `git` command line, for the file browser and the blog.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// Name of the variable that holds the GitHub token for the blog.
pub const TOKEN_VAR: &str = "BLOG_GITHUB_TOKEN";

/// Longest that one git command may take, so a dead connection can't hold up
/// the blog for good.
const TIME_LIMIT: Duration = Duration::from_secs(60);

/// Runs git in `repo` and returns what it printed, or `None` if it failed.
pub fn git_output(repo: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

#[derive(Debug)]
pub struct RepoStatus {
    pub dirty: bool,
    pub ahead: usize,
    pub behind: usize,
    pub upstream: Option<String>,
}

pub fn repo_status(root: &Path) -> RepoStatus {
    let dirty = git_output(root, &["status", "--porcelain"]).is_some_and(|s| !s.is_empty());
    let upstream = git_output(
        root,
        &[
            "rev-parse",
            "--abbrev-ref",
            "--symbolic-full-name",
            "@{upstream}",
        ],
    )
    .filter(|s| !s.is_empty());
    let (ahead, behind) = match &upstream {
        Some(_) => {
            let counts = git_output(
                root,
                &["rev-list", "--left-right", "--count", "HEAD...@{upstream}"],
            )
            .unwrap_or_default();
            let mut it = counts.split_whitespace();
            (
                it.next().and_then(|n| n.parse().ok()).unwrap_or(0),
                it.next().and_then(|n| n.parse().ok()).unwrap_or(0),
            )
        }
        None => (0, 0),
    };
    RepoStatus {
        dirty,
        ahead,
        behind,
        upstream,
    }
}

pub enum RefreshResult {
    UpToDate,
    Pulled,
    DirtySkipped,
    FetchFailed,
    PullFailed,
    NoUpstream,
}

pub fn fetch_and_pull(root: &Path) -> RefreshResult {
    if git_output(root, &["fetch", "origin", "--quiet"]).is_none() {
        return RefreshResult::FetchFailed;
    }
    let status = repo_status(root);
    if status.upstream.is_none() {
        return RefreshResult::NoUpstream;
    }
    if status.behind == 0 {
        return RefreshResult::UpToDate;
    }
    if status.dirty {
        return RefreshResult::DirtySkipped;
    }
    if git_output(root, &["pull", "--ff-only", "--quiet"]).is_some() {
        RefreshResult::Pulled
    } else {
        RefreshResult::PullFailed
    }
}

/// Runs a git command and returns what it printed, or git's own words on what
/// went wrong.
fn run(command: &mut Command, limit: Duration) -> Result<String, String> {
    let mut child = command
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not run git: {e}"))?;

    let deadline = Instant::now() + limit;
    while matches!(child.try_wait(), Ok(None)) {
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("no answer after {} seconds", limit.as_secs()));
        }
        thread::sleep(Duration::from_millis(20));
    }

    let out = child
        .wait_with_output()
        .map_err(|e| format!("could not run git: {e}"))?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).trim().to_string());
    }
    let error = String::from_utf8_lossy(&out.stderr).trim().to_string();
    Err(if error.is_empty() {
        format!("git stopped with {}", out.status)
    } else {
        error
    })
}

/// A copy of a GitHub repository that the server commits to.
///
/// It never throws away changes it didn't make: it refuses to touch a copy
/// with uncommitted changes, and undoes only its own commits.
#[derive(Debug)]
pub struct Checkout {
    dir: PathBuf,
    url: String,
    /// `key=value` settings given to every command, so that none are stored.
    config: Vec<String>,
}

impl Checkout {
    /// `author` is `Name <email>`. With `has_token`, git signs in to the
    /// repository's host with the token in [`TOKEN_VAR`].
    pub fn new(dir: &Path, url: &str, author: Option<&str>, has_token: bool) -> Self {
        let mut config: Vec<String> = [
            // A symlink in the repository must not lead to the server's files.
            "core.symlinks=false",
            "commit.gpgSign=false",
            // Give up on a connection that has gone quiet.
            "http.lowSpeedLimit=1000",
            "http.lowSpeedTime=20",
        ]
        .map(String::from)
        .to_vec();

        if let Some((name, email)) = author
            .and_then(|author| author.trim().strip_suffix('>'))
            .and_then(|author| author.rsplit_once('<'))
        {
            config.push(format!("user.name={}", name.trim()));
            config.push(format!("user.email={}", email.trim()));
        }
        if has_token {
            // Git asks this helper for the login, and the helper reads the
            // token from the environment. That keeps the token out of
            // command lines, files and logs. The first, empty helper turns
            // off any others set up on this machine.
            config.push("credential.helper=".to_string());
            config.push(format!(
                "credential.{}.helper=!f() {{ test \"$1\" = get && printf \
                 'username=x-access-token\\npassword=%s\\n' \"${TOKEN_VAR}\"; }}; f",
                host(url)
            ));
        }

        Self {
            dir: dir.to_path_buf(),
            url: url.to_string(),
            config,
        }
    }

    /// Brings the copy up to date with GitHub, downloading it first if needed.
    pub fn update(&self) -> Result<(), String> {
        if !self.dir.join(".git").exists() {
            return self.download();
        }
        let origin = self.git(&["config", "--get", "remote.origin.url"])?;
        if origin != self.url {
            return Err(format!(
                "{} is a copy of {origin}, not of {}",
                self.dir.display(),
                self.url
            ));
        }
        if !self.git(&["status", "--porcelain"])?.is_empty() {
            return Err(format!(
                "{} has changes that are not committed",
                self.dir.display()
            ));
        }
        self.git(&["fetch", "--quiet", "origin"])?;
        self.git(&["merge", "--quiet", "--ff-only", "@{upstream}"])?;
        Ok(())
    }

    /// Commits the change that was just made to `path` and pushes it. If
    /// either fails, `path` goes back to how it was.
    pub fn publish(&self, path: &str, message: &str) -> Result<(), String> {
        let before = self.git(&["rev-parse", "HEAD"])?;
        let result = self
            .git(&["add", "--", path])
            .and_then(|_| self.git(&["commit", "--quiet", "-m", message]))
            .and_then(|_| self.git(&["push", "--quiet", "origin", "HEAD"]));
        let Err(error) = result else {
            return Ok(());
        };

        let undone = self.git(&["reset", "--soft", &before]).and_then(|_| {
            self.git(&[
                "restore",
                "--source=HEAD",
                "--staged",
                "--worktree",
                "--",
                path,
            ])
        });
        Err(match undone {
            Ok(_) => error,
            Err(undo_error) => format!("{error}\nUndoing the change failed too: {undo_error}"),
        })
    }

    fn download(&self) -> Result<(), String> {
        let existed = self.dir.exists();
        let mut command = self.command();
        command
            .args(["clone", "--quiet", "--depth", "1", "--", &self.url])
            .arg(&self.dir);
        let result = run(&mut command, TIME_LIMIT);
        if result.is_err() && !existed {
            // Git cleans up after a failed download, unless it was stopped.
            let _ = std::fs::remove_dir_all(&self.dir);
        }
        result.map(|_| ())
    }

    /// Runs git in the copy. `--git-dir` stops git from looking for a
    /// repository in the parent folders, where it would find this website's.
    fn git(&self, args: &[&str]) -> Result<String, String> {
        let mut command = self.command();
        command
            .arg("-C")
            .arg(&self.dir)
            .arg("--git-dir=.git")
            .args(args);
        run(&mut command, TIME_LIMIT)
    }

    fn command(&self) -> Command {
        let mut command = Command::new("git");
        for setting in &self.config {
            command.arg("-c").arg(setting);
        }
        command
    }
}

/// "https://github.com/net-4/samlike-blog.git" -> "https://github.com"
fn host(url: &str) -> &str {
    let start = url.find("://").map_or(0, |i| i + 3);
    let end = url[start..].find('/').map_or(url.len(), |i| start + i);
    &url[..end]
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// A folder that is deleted when the test ends.
    pub struct TempDir(pub PathBuf);

    impl TempDir {
        pub fn new() -> Self {
            static COUNT: AtomicU32 = AtomicU32::new(0);
            let n = COUNT.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!("samlike-test-{}-{n}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Runs git as a separate person would, outside the server's copy.
    pub fn sh(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args([
                "-c",
                "user.name=Someone",
                "-c",
                "user.email=someone@example.com",
            ])
            .args(["-c", "commit.gpgSign=false"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// Stands in for GitHub: a bare repository with one commit on `main`, and
    /// a second person's copy of it at `other`.
    pub fn fake_github(temp: &TempDir) -> String {
        let bare = temp.0.join("github.git");
        let other = temp.0.join("other");
        let (bare_path, other_path) = (bare.to_str().unwrap(), other.to_str().unwrap());
        sh(
            &temp.0,
            &["init", "--quiet", "--bare", "-b", "main", bare_path],
        );
        sh(&temp.0, &["clone", "--quiet", bare_path, other_path]);
        commit_as_other(temp, "README.md", "Posts\n");
        bare_path.to_string()
    }

    pub fn commit_as_other(temp: &TempDir, path: &str, contents: &str) {
        let other = temp.0.join("other");
        let file = other.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, contents).unwrap();
        sh(&other, &["add", "--all"]);
        sh(&other, &["commit", "--quiet", "-m", "Edit on GitHub"]);
        sh(&other, &["push", "--quiet", "origin", "HEAD:main"]);
    }

    pub fn write_hook(path: &Path, script: &str) {
        use std::os::unix::fs::PermissionsExt;
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn checkout(temp: &TempDir) -> (Checkout, PathBuf) {
        let url = fake_github(temp);
        let dir = temp.0.join("blog");
        let author = Some("Sam Like <sam@example.com>");
        let checkout = Checkout::new(&dir, &url, author, false);
        checkout.update().unwrap();
        (checkout, dir)
    }

    #[test]
    fn publishes_as_the_author() {
        let temp = TempDir::new();
        let (checkout, dir) = checkout(&temp);

        fs::write(dir.join("a.md"), "hello").unwrap();
        checkout.publish("a.md", "Add a").unwrap();

        let github = temp.0.join("github.git");
        assert_eq!(sh(&github, &["show", "main:a.md"]), "hello");
        assert_eq!(
            sh(
                &github,
                &["log", "-1", "--format=%an <%ae> %cn <%ce> %s", "main"]
            ),
            "Sam Like <sam@example.com> Sam Like <sam@example.com> Add a"
        );
    }

    #[test]
    fn update_brings_in_edits_made_on_github() {
        let temp = TempDir::new();
        let (checkout, dir) = checkout(&temp);
        commit_as_other(&temp, "b.md", "from github");
        checkout.update().unwrap();
        assert_eq!(fs::read_to_string(dir.join("b.md")).unwrap(), "from github");
    }

    #[test]
    fn a_refused_push_undoes_new_changed_and_deleted_files() {
        let temp = TempDir::new();
        let (checkout, dir) = checkout(&temp);
        let before = sh(&dir, &["rev-parse", "HEAD"]);
        let hook = temp.0.join("github.git/hooks/pre-receive");
        write_hook(&hook, "echo 'not today' >&2; exit 1");

        fs::write(dir.join("new.md"), "new").unwrap();
        let error = checkout.publish("new.md", "Add").unwrap_err();
        assert!(error.contains("not today"), "{error}");
        assert!(!dir.join("new.md").exists());

        fs::write(dir.join("README.md"), "changed").unwrap();
        checkout.publish("README.md", "Change").unwrap_err();
        assert_eq!(
            fs::read_to_string(dir.join("README.md")).unwrap(),
            "Posts\n"
        );

        fs::remove_file(dir.join("README.md")).unwrap();
        checkout.publish("README.md", "Delete").unwrap_err();
        assert!(dir.join("README.md").exists());

        assert_eq!(sh(&dir, &["rev-parse", "HEAD"]), before);
        assert_eq!(sh(&dir, &["status", "--porcelain"]), "");
        fs::remove_file(hook).unwrap();
        fs::write(dir.join("new.md"), "new").unwrap();
        checkout.publish("new.md", "Add").unwrap();
    }

    #[test]
    fn a_push_that_loses_a_race_is_undone_and_works_on_the_next_try() {
        let temp = TempDir::new();
        let (checkout, dir) = checkout(&temp);
        // Someone else pushes after our update, just before our own push.
        let other = temp.0.join("other");
        let hook = dir.join(".git/hooks/pre-push");
        write_hook(
            &hook,
            &format!(
                "unset GIT_DIR; cd '{}' && echo x > race.md && git add race.md && \
                 git -c user.name=o -c user.email=o@example.com -c commit.gpgSign=false \
                 commit -qm race && git push -q origin HEAD:main",
                other.display()
            ),
        );
        fs::write(dir.join("mine.md"), "mine").unwrap();
        let error = checkout.publish("mine.md", "Add mine").unwrap_err();
        assert!(error.contains("rejected"), "{error}");
        assert!(!dir.join("mine.md").exists());

        fs::remove_file(hook).unwrap();
        checkout.update().unwrap();
        fs::write(dir.join("mine.md"), "mine").unwrap();
        checkout.publish("mine.md", "Add mine").unwrap();
        let files = sh(
            &temp.0.join("github.git"),
            &["ls-tree", "--name-only", "main"],
        );
        assert_eq!(files, "README.md\nmine.md\nrace.md");
    }

    #[test]
    fn never_touches_a_copy_with_other_changes_or_another_origin() {
        let temp = TempDir::new();
        let (checkout, dir) = checkout(&temp);
        fs::write(dir.join("README.md"), "work in progress").unwrap();
        let error = checkout.update().unwrap_err();
        assert!(error.contains("not committed"), "{error}");
        assert_eq!(
            fs::read_to_string(dir.join("README.md")).unwrap(),
            "work in progress"
        );

        let error = Checkout::new(&dir, "https://example.com/x.git", None, false)
            .update()
            .unwrap_err();
        assert!(error.contains("is a copy of"), "{error}");
    }

    #[test]
    fn a_failed_download_leaves_nothing_behind() {
        let temp = TempDir::new();
        let dir = temp.0.join("blog");
        let missing = temp.0.join("missing.git");
        let checkout = Checkout::new(&dir, missing.to_str().unwrap(), None, false);
        checkout.update().unwrap_err();
        assert!(!dir.exists());
    }

    #[test]
    fn symlinks_in_the_repository_are_not_followed() {
        let temp = TempDir::new();
        let url = fake_github(&temp);
        let other = temp.0.join("other");
        std::os::unix::fs::symlink("/etc/passwd", other.join("link.png")).unwrap();
        commit_as_other(&temp, "c.md", "c");

        let dir = temp.0.join("blog");
        Checkout::new(&dir, &url, None, false).update().unwrap();
        assert_eq!(
            fs::read_to_string(dir.join("link.png")).unwrap(),
            "/etc/passwd"
        );
        assert!(!dir.join("link.png").is_symlink());
    }

    #[test]
    fn the_token_goes_only_to_the_repository_host() {
        let url = "https://github.com/net-4/samlike-blog.git";
        let checkout = Checkout::new(Path::new("blog"), url, None, true);
        let ask = |host: &str| {
            let input = format!("protocol=https\nhost={host}\npath=net-4/samlike-blog.git\n\n");
            let mut child = checkout
                .command()
                .args(["credential", "fill"])
                .env(TOKEN_VAR, "s3cret")
                .env("GIT_TERMINAL_PROMPT", "0")
                .env("GIT_ASKPASS", "false")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            use std::io::Write;
            let mut stdin = child.stdin.take().unwrap();
            stdin.write_all(input.as_bytes()).unwrap();
            drop(stdin);
            String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap()
        };
        assert!(ask("github.com").contains("password=s3cret"));
        assert!(!ask("example.com").contains("s3cret"));
        assert!(!format!("{:?}", checkout.command()).contains("s3cret"));
    }

    #[test]
    fn a_command_that_hangs_is_stopped() {
        let started = Instant::now();
        let error = run(
            Command::new("git").args(["-c", "alias.nap=!sleep 5", "nap"]),
            Duration::from_millis(200),
        )
        .unwrap_err();
        assert!(error.contains("no answer"), "{error}");
        assert!(started.elapsed() < Duration::from_secs(3));
    }
}
