//! GitHub-style file browser over the local `samlike/` checkout.
//!
//! Reads the working tree from disk (no GitHub API, no network) and, when
//! git is available, shows the last commit touching each entry via
//! `git log -1 -- <path>`.

use crate::docs::render_markdown;
use crate::highlight::highlight;
use crate::layout::{escape_html, render};
use crate::routes::AppState;
use axum::extract::{Path, Query, State};
use axum::http::{header, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use std::collections::HashMap;
use std::path::{Path as FsPath, PathBuf};
use std::process::Command;

const FOLDER_SVG: &str = r##"<svg class="icon" width="18" height="18" viewBox="0 0 18 18" fill="#7aa5d2" aria-hidden="true"><path d="M2 4.5A1.5 1.5 0 0 1 3.5 3h3l2 2h4.5A1.5 1.5 0 0 1 14.5 6.5v7A1.5 1.5 0 0 1 13 15H3.5A1.5 1.5 0 0 1 2 13.5v-9z"/></svg>"##;

/// Colored badge tile with a short label, e.g. a blue "C" for `.c` files.
fn badge(fill: &str, label: &str) -> String {
    format!(
        r##"<svg class="icon" width="18" height="18" viewBox="0 0 18 18" aria-hidden="true"><rect width="18" height="18" rx="3" fill="{fill}"/><text x="9" y="12.5" text-anchor="middle" font-family="ui-monospace, monospace" font-size="10" font-weight="700" fill="#fff">{label}</text></svg>"##,
    )
}

fn file_icon(fill: &str) -> String {
    format!(
        r##"<svg class="icon" width="18" height="18" viewBox="0 0 18 18" fill="{fill}" aria-hidden="true"><path d="M4 1.5A1.5 1.5 0 0 0 2.5 3v12a1.5 1.5 0 0 0 1.5 1.5h10A1.5 1.5 0 0 0 15.5 15V5L11.5 1H4z"/></svg>"##
    )
}

/// Custom per-type icon for a file (or the folder icon for directories).
fn icon_for(name: &str, is_dir: bool) -> String {
    if is_dir {
        return FOLDER_SVG.to_string();
    }
    if name == "CMakeLists.txt" {
        // Red/blue split tile, after the CMake logo's colours.
        return r##"<svg class="icon" width="18" height="18" viewBox="0 0 18 18" aria-hidden="true"><rect width="18" height="18" rx="3" fill="#1f7ac8"/><path d="M0 3A3 3 0 0 1 3 0h12A3 3 0 0 1 18 3v6H0z" fill="#e60012"/><text x="9" y="12.5" text-anchor="middle" font-family="ui-monospace, monospace" font-size="10" font-weight="700" fill="#fff">C</text></svg>"##.to_string();
    }
    match name {
        ".clang-format" => return badge("#007acc", "≡"),
        ".clangd" => return badge("#007acc", "◆"),
        ".gitignore" => return file_icon("#e8590c"),
        _ => {}
    }
    match FsPath::new(name).extension().and_then(|e| e.to_str()) {
        Some("c") => badge("#00599c", "C"),
        Some("h") => badge("#6e4a8e", "H"),
        Some("asm") => r##"<svg class="icon" width="18" height="18" viewBox="0 0 18 18" aria-hidden="true"><g fill="#e67e22"><rect x="5" y="5" width="8" height="8" rx="1.5"/><rect x="2" y="6.5" width="3" height="1.6"/><rect x="2" y="9.9" width="3" height="1.6"/><rect x="13" y="6.5" width="3" height="1.6"/><rect x="13" y="9.9" width="3" height="1.6"/><rect x="6.5" y="2" width="1.6" height="3"/><rect x="9.9" y="2" width="1.6" height="3"/><rect x="6.5" y="13" width="1.6" height="3"/><rect x="9.9" y="13" width="1.6" height="3"/></g></svg>"##.to_string(),
        Some("sh") => badge("#4caf50", ">_"),
        Some("md") => badge("#083fa1", "M"),
        _ => file_icon("#6b7280"),
    }
}

pub fn resolve_repo_root() -> PathBuf {
    if let Ok(dir) = std::env::var("REPO_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    for candidate in [PathBuf::from("../samlike"), PathBuf::from("samlike")] {
        if candidate.is_dir() {
            return candidate;
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors() {
            let candidate = ancestor.join("samlike");
            if candidate.is_dir() {
                return candidate;
            }
        }
    }
    PathBuf::from("../samlike")
}

pub async fn files_root(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    browse(&state, "", params).await
}

pub async fn files_path(
    State(state): State<AppState>,
    Path(path): Path<String>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    browse(&state, &path, params).await
}

/// POST /files/refresh, fetch from the remote, then pull --ff-only only
/// when the checkout is clean and behind. Redirects back to /files with a
/// `refreshed=…` token that the listing turns into a banner.
pub async fn files_refresh(State(state): State<AppState>) -> Response {
    let root = state.repo_root.clone();
    let result = tokio::task::spawn_blocking(move || fetch_and_pull(&root))
        .await
        .unwrap_or(RefreshResult::FetchFailed);
    let token = match result {
        RefreshResult::UpToDate => "up-to-date",
        RefreshResult::Pulled => "pulled",
        RefreshResult::DirtySkipped => "dirty",
        RefreshResult::FetchFailed => "fetch-failed",
        RefreshResult::PullFailed => "pull-failed",
        RefreshResult::NoUpstream => "no-upstream",
    };
    Response::builder()
        .status(StatusCode::SEE_OTHER)
        .header(header::LOCATION, format!("/files?refreshed={token}"))
        .body(Default::default())
        .expect("valid redirect response")
}

#[derive(Debug)]
struct RepoStatus {
    dirty: bool,
    ahead: usize,
    behind: usize,
    upstream: Option<String>,
}

fn repo_status(root: &FsPath) -> RepoStatus {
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

enum RefreshResult {
    UpToDate,
    Pulled,
    DirtySkipped,
    FetchFailed,
    PullFailed,
    NoUpstream,
}

fn fetch_and_pull(root: &FsPath) -> RefreshResult {
    if git_output(root, &["fetch", "origin", "--quiet"]).is_none() {
        return RefreshResult::FetchFailed;
    }
    let status = repo_status(root);
    let Some(upstream) = status.upstream else {
        return RefreshResult::NoUpstream;
    };
    let _ = upstream;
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

async fn browse(state: &AppState, rel_raw: &str, params: HashMap<String, String>) -> Response {
    let root = &state.repo_root;
    if !root.is_dir() {
        return html_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            &state.docs,
            "samlike not found",
            "<h1>samlike checkout not found</h1><p>The file browser could not find the <code>samlike/</code> directory. Set <code>REPO_DIR</code> to its path.</p>",
        );
    }

    let rel = rel_raw.trim_matches('/');
    let target = match safe_join(root, rel) {
        Some(path) => path,
        None => {
            return html_response(
                StatusCode::NOT_FOUND,
                &state.docs,
                "Not found",
                "<h1>404: file not found</h1><p>That path does not exist in the <code>samlike</code> repository.</p>",
            )
        }
    };

    if target.is_dir() {
        listing_response(state, root, rel, &params)
    } else if target.is_file() {
        file_response(state, root, rel, &target, &params)
    } else {
        html_response(
            StatusCode::NOT_FOUND,
            &state.docs,
            "Not found",
            "<h1>404: file not found</h1><p>That path is neither a file nor a directory.</p>",
        )
    }
}

fn html_response(
    status: StatusCode,
    docs: &crate::docs::Docs,
    title: &str,
    content: &str,
) -> Response {
    (status, Html(render(docs, title, None, content))).into_response()
}

/// Resolve `rel` under `root`, rejecting traversal and `.git`.
/// Returns the canonical path, or `None` if invalid / missing.
fn safe_join(root: &FsPath, rel: &str) -> Option<PathBuf> {
    let root_canonical = root.canonicalize().ok()?;
    if rel.is_empty() {
        return Some(root_canonical);
    }
    let mut target = root_canonical.clone();
    for segment in rel.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." || segment == ".git" {
            return None;
        }
        target.push(segment);
    }
    let canonical = target.canonicalize().ok()?;
    if canonical.starts_with(&root_canonical) {
        Some(canonical)
    } else {
        None
    }
}

#[derive(Debug)]
struct Commit {
    full: String,
    short: String,
    date: String,
    subject: String,
}

fn git_output(repo: &FsPath, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn last_commit(repo: &FsPath, rel: &str) -> Option<Commit> {
    let mut args: Vec<&str> = vec![
        "log",
        "-1",
        "--format=%H%x09%h%x09%ad%x09%s",
        "--date=short",
    ];
    if !rel.is_empty() {
        args.push("--");
        args.push(rel);
    }
    let line = git_output(repo, &args)?;
    let mut parts = line.split('\t');
    Some(Commit {
        full: parts.next()?.to_string(),
        short: parts.next()?.to_string(),
        date: parts.next()?.to_string(),
        subject: parts.next().unwrap_or("").to_string(),
    })
}

fn current_branch(repo: &FsPath) -> String {
    git_output(repo, &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_else(|| "main".to_string())
}

fn url_encode_segment(segment: &str) -> String {
    let mut out = String::new();
    for byte in segment.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn url_for(rel: &str) -> String {
    if rel.is_empty() {
        return "/files".to_string();
    }
    format!(
        "/files/{}",
        rel.split('/')
            .map(url_encode_segment)
            .collect::<Vec<_>>()
            .join("/")
    )
}

fn github_blob(rel: &str) -> String {
    format!(
        "https://github.com/net-4/samlike/blob/main/{}",
        rel.split('/')
            .map(url_encode_segment)
            .collect::<Vec<_>>()
            .join("/")
    )
}

fn breadcrumbs(rel: &str) -> String {
    let mut html = String::from("<nav class=\"crumbs\" aria-label=\"Breadcrumb\">");
    html.push_str("<a href=\"/files\">samlike</a>");
    let mut acc = String::new();
    for (i, segment) in rel.split('/').filter(|s| !s.is_empty()).enumerate() {
        acc.push_str(segment);
        html.push_str(" <span class=\"crumb-sep\">/</span> ");
        if i + 1 == rel.split('/').filter(|s| !s.is_empty()).count() {
            html.push_str(&format!("<strong>{}</strong>", escape_html(segment)));
        } else {
            html.push_str(&format!(
                "<a href=\"{}\">{}</a>",
                url_for(&acc),
                escape_html(segment)
            ));
        }
        acc.push('/');
    }
    html.push_str("</nav>");
    html
}

struct Entry {
    name: String,
    is_dir: bool,
    rel: String,
    commit: Option<Commit>,
}

fn listing_response(
    state: &AppState,
    root: &FsPath,
    rel: &str,
    params: &HashMap<String, String>,
) -> Response {
    let dir = safe_join(root, rel).unwrap_or_else(|| root.to_path_buf());
    let mut entries: Vec<Entry> = Vec::new();
    if let Ok(read) = std::fs::read_dir(&dir) {
        for item in read.flatten() {
            let name = item.file_name().to_string_lossy().to_string();
            if name == ".git" {
                continue;
            }
            let is_dir = item.file_type().is_ok_and(|t| t.is_dir());
            let entry_rel = if rel.is_empty() {
                name.clone()
            } else {
                format!("{rel}/{name}")
            };
            entries.push(Entry {
                name,
                is_dir,
                commit: last_commit(root, &entry_rel),
                rel: entry_rel,
            });
        }
    }
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    let head = last_commit(root, "");
    let mut content = String::from("<h1>net-4 / <strong>samlike</strong></h1>");
    if let Some(head) = &head {
        content.push_str(&format!(
            "<p class=\"repo-meta\"><span class=\"branch\">{}</span> \
             <a href=\"https://github.com/net-4/samlike/commit/{}\">{}</a> \
             {} · <span class=\"muted\">{}</span></p>",
            escape_html(&current_branch(root)),
            head.full,
            escape_html(&head.short),
            escape_html(&head.subject),
            escape_html(&head.date)
        ));
    } else {
        content.push_str(&format!(
            "<p class=\"repo-meta\"><span class=\"branch\">{}</span> <span class=\"muted\">(git history unavailable)</span></p>",
            escape_html(&current_branch(root))
        ));
    }

    // Sync status vs the last fetched remote state + a manual refresh.
    // (Fetching only happens when the button is pressed, never implicitly.)
    let sync = repo_status(root);
    let sync_text = match &sync.upstream {
        Some(upstream) if sync.ahead == 0 && sync.behind == 0 => {
            format!("Up to date with {upstream}")
        }
        Some(upstream) => format!(
            "{} behind · {} ahead of {upstream}",
            sync.behind, sync.ahead
        ),
        None => "No upstream branch configured".to_string(),
    };
    content.push_str(&format!(
        "<p class=\"sync-status\"><span class=\"muted\">{}</span>{} \
         <form class=\"refresh-form\" method=\"post\" action=\"/files/refresh\">\
         <button class=\"button ghost\" type=\"submit\">Check for updates</button></form></p>",
        escape_html(&sync_text),
        if sync.dirty {
            " · <span class=\"muted\">working tree has uncommitted changes</span>"
        } else {
            ""
        }
    ));
    if let Some(refreshed) = params.get("refreshed") {
        let banner = match refreshed.as_str() {
            "pulled" => "Fetched and pulled new commits from the remote.",
            "up-to-date" => "Fetched, already up to date.",
            "dirty" => {
                "Fetched, but the working tree has uncommitted changes, so the pull was skipped."
            }
            "fetch-failed" => {
                "Fetch failed (network or remote unavailable). Showing the local checkout."
            }
            "pull-failed" => "Fetch succeeded, but the pull failed. Showing the local checkout.",
            "no-upstream" => "No upstream branch is configured for this checkout.",
            _ => "",
        };
        if !banner.is_empty() {
            content.push_str(&format!("<p class=\"banner\">{}</p>", escape_html(banner)));
        }
    }

    content.push_str(&breadcrumbs(rel));

    if entries.is_empty() {
        content.push_str("<p class=\"muted\">Empty directory.</p>");
    } else {
        content.push_str("<table class=\"files-table\"><thead><tr><th>Name</th><th class=\"commit-col\">Last commit</th><th class=\"commit-col\">Date</th></tr></thead><tbody>");
        for entry in &entries {
            let href = if entry.is_dir {
                format!("{}/", url_for(&entry.rel))
            } else {
                url_for(&entry.rel)
            };
            let icon = icon_for(&entry.name, entry.is_dir);
            content.push_str(&format!(
                "<tr><td><a class=\"file-link\" href=\"{}\">{icon} {}</a></td>",
                href,
                escape_html(&entry.name)
            ));
            match &entry.commit {
                Some(commit) => {
                    content.push_str(&format!(
                        "<td class=\"commit-col\"><a href=\"https://github.com/net-4/samlike/commit/{}\">{}</a> <span class=\"muted\">{}</span></td><td class=\"commit-col\">{}</td>",
                        commit.full,
                        escape_html(&commit.short),
                        escape_html(&commit.subject),
                        escape_html(&commit.date)
                    ));
                }
                None => content.push_str("<td class=\"commit-col muted\">n/a</td><td class=\"commit-col muted\">n/a</td>"),
            }
            content.push_str("</tr>");
        }
        content.push_str("</tbody></table>");
    }

    let title = if rel.is_empty() {
        "samlike files".to_string()
    } else {
        rel.split('/').next_back().unwrap_or("files").to_string()
    };
    html_response(StatusCode::OK, &state.docs, &title, &content)
}

fn language_for(path: &str) -> &'static str {
    match FsPath::new(path).extension().and_then(|e| e.to_str()) {
        Some("c") | Some("h") => "c",
        Some("asm") => "asm",
        Some("sh") => "sh",
        _ => "",
    }
}

fn human_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KiB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0))
    }
}

fn file_response(
    state: &AppState,
    _root: &FsPath,
    rel: &str,
    target: &FsPath,
    params: &HashMap<String, String>,
) -> Response {
    if params.get("raw").is_some_and(|v| v == "1") {
        return match std::fs::read(target) {
            Ok(bytes) => Response::builder()
                .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
                .body(bytes.into())
                .expect("valid raw response"),
            Err(_) => html_response(
                StatusCode::NOT_FOUND,
                &state.docs,
                "Not found",
                "<h1>404: file not found</h1>",
            ),
        };
    }

    let name = target.file_name().and_then(|n| n.to_str()).unwrap_or(rel);
    let icon = icon_for(name, false);
    let meta = std::fs::metadata(target).ok();
    let size = meta.map(|m| m.len()).unwrap_or(0);

    match std::fs::read(target) {
        Err(_) => html_response(
            StatusCode::NOT_FOUND,
            &state.docs,
            "Not found",
            "<h1>404: file not found</h1>",
        ),
        Ok(bytes) if bytes.contains(&0) => html_response(
            StatusCode::OK,
            &state.docs,
            name,
            &format!(
                "<h1>{} {}</h1>{}<p class=\"muted\">{} · binary file, content not shown.</p>\
                 <p class=\"file-actions\"><a class=\"button ghost\" href=\"{}?raw=1\">Raw</a> \
                 <a class=\"button ghost\" href=\"{}\">View on GitHub</a></p>",
                icon.clone(),
                escape_html(name),
                breadcrumbs(rel),
                human_size(size),
                url_for(rel),
                github_blob(rel)
            ),
        ),
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            let is_md = FsPath::new(name).extension().is_some_and(|e| e == "md");
            if is_md && params.get("view").is_none_or(|v| v != "code") {
                let content = format!(
                    "<h1>{} {}</h1>{}<p class=\"file-actions\">\
                     <a class=\"button ghost\" href=\"{}?view=code\">View code</a> \
                     <a class=\"button ghost\" href=\"{}?raw=1\">Raw</a> \
                     <a class=\"button ghost\" href=\"{}\">View on GitHub</a></p>{}",
                    icon.clone(),
                    escape_html(name),
                    breadcrumbs(rel),
                    url_for(rel),
                    url_for(rel),
                    github_blob(rel),
                    render_markdown(&text)
                );
                return html_response(StatusCode::OK, &state.docs, name, &content);
            }

            let lang = language_for(name);
            let highlighted = highlight(&text, lang);
            let line_count = text.lines().count();
            let numbers = (1..=line_count)
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join("<br>");
            let content = format!(
                "<h1>{} {}</h1>{}<p class=\"muted\">{} · {} lines</p>\
                 <p class=\"file-actions\">\
                 <a class=\"button ghost\" href=\"{}?raw=1\">Raw</a> \
                 <a class=\"button ghost\" href=\"{}\">View on GitHub</a></p>\
                 <div class=\"file-view\"><div class=\"line-numbers\" aria-hidden=\"true\">{numbers}</div>\
                 <pre><code class=\"language-{lang}\">{highlighted}</code></pre></div>",
                icon.clone(), escape_html(name),
                breadcrumbs(rel),
                human_size(size),
                line_count,
                url_for(rel),
                github_blob(rel),
            );
            html_response(StatusCode::OK, &state.docs, name, &content)
        }
    }
}
