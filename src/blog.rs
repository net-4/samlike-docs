//! The blog: Markdown posts, written in the browser at `/admin`.
//!
//! The blog folder holds `posts/<slug>.md` and `images/`. With `BLOG_REPO`
//! set, that folder is a copy of a GitHub repository and every change is
//! committed and pushed, because the server's own disk does not last. The
//! posts are kept in memory, so reading the blog never waits for GitHub.

use crate::docs::{front_matter, matching_snippet, render_markdown_with_toc, Docs};
use crate::files::url_encode_segment;
use crate::git::{Checkout, TOKEN_VAR};
use crate::layout::{escape_html, render, render_page, Page};
use crate::routes::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path as FsPath, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, RwLock};

const CHANGED_SINCE_OPENED: &str = "This post was changed or deleted after you opened it, \
    for example in another tab. Copy your text, open the post again and add your changes there.";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Post {
    /// Name of the file, and last part of the post's address.
    pub slug: String,
    pub title: String,
    /// `YYYY-MM-DD`
    pub date: String,
    pub tags: Vec<String>,
    pub summary: String,
    /// Drafts are only shown in the editor.
    pub draft: bool,
    /// Markdown, without the front matter.
    pub source: String,
}

impl Post {
    pub fn parse(slug: &str, text: &str) -> Self {
        let text = text.replace("\r\n", "\n");
        let (fields, body) = front_matter(&text);
        let field = |name: &str| fields.get(name).copied().unwrap_or("");
        let title = match field("title") {
            "" => slug.replace('-', " "),
            title => title.to_string(),
        };
        // A date that isn't one would sort the post into the wrong place.
        let date = Some(field("date")).filter(|date| parse_date(date).is_some());
        Self {
            slug: slug.to_string(),
            title,
            date: date.unwrap_or("").to_string(),
            tags: parse_tags(field("tags")),
            summary: field("summary").to_string(),
            // Anything but a clear "false" keeps the post private.
            draft: fields.get("draft").is_some_and(|value| *value != "false"),
            source: clean_source(body),
        }
    }

    pub fn to_file(&self) -> String {
        let mut text = String::from("---\n");
        for (name, value) in [
            ("title", self.title.as_str()),
            ("date", &self.date),
            ("tags", &self.tags.join(", ")),
            ("summary", &self.summary),
            ("draft", if self.draft { "true" } else { "false" }),
        ] {
            if !value.is_empty() {
                text.push_str(&format!("{name}: {value}\n"));
            }
        }
        text.push_str(&format!("---\n\n{}\n", self.source));
        text
    }

    /// Changes whenever the post does. The editor sends it back when saving,
    /// so that newer work is never overwritten.
    pub fn version(&self) -> String {
        // FNV-1a
        let hash = self
            .to_file()
            .bytes()
            .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
            });
        format!("{hash:016x}")
    }

    /// What is wrong with the post, if anything.
    pub fn check(&self) -> Result<(), String> {
        if self.title.is_empty() {
            return Err("Give the post a title.".to_string());
        }
        if !valid_slug(&self.slug) {
            return Err(
                "The address can only have lowercase letters, digits and single dashes, \
                 up to 80 characters, and can't be “images” or “tags”."
                    .to_string(),
            );
        }
        if parse_date(&self.date).is_none() {
            return Err("Pick a date.".to_string());
        }
        Ok(())
    }
}

/// Browsers send line breaks as CRLF, files use LF. Blank lines before and
/// after the text are dropped, but not the indentation of its first line.
pub fn clean_source(text: &str) -> String {
    text.replace("\r\n", "\n")
        .trim_start_matches('\n')
        .trim_end()
        .to_string()
}

/// "C++, Browser engines, c++" -> ["c++", "browser-engines"]
pub fn parse_tags(text: &str) -> Vec<String> {
    let mut tags = Vec::new();
    for tag in text.split(',') {
        let tag = tag
            .split_whitespace()
            .collect::<Vec<_>>()
            .join("-")
            .to_lowercase();
        if tag.chars().any(char::is_alphanumeric) && !tags.contains(&tag) {
            tags.push(tag);
        }
    }
    tags
}

const MAX_SLUG_LENGTH: usize = 80;

/// "Why samlike exists!" -> "why-samlike-exists"
pub fn slug_from(text: &str) -> String {
    let mut slug = text
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .to_lowercase();
    slug.truncate(MAX_SLUG_LENGTH);
    slug.trim_end_matches('-').to_string()
}

fn valid_slug(slug: &str) -> bool {
    // `/blog/images` and `/blog/tags` are taken by the blog itself.
    slug == slug_from(slug) && !["", "images", "tags"].contains(&slug)
}

/// Year, month and day of a real `YYYY-MM-DD` date.
fn parse_date(date: &str) -> Option<(u32, usize, u32)> {
    let digits = |(i, b): (usize, u8)| {
        if i == 4 || i == 7 {
            b == b'-'
        } else {
            b.is_ascii_digit()
        }
    };
    if date.len() != 10 || !date.bytes().enumerate().all(digits) {
        return None;
    }
    let (year, month, day) = (
        date[..4].parse::<u32>().ok()?,
        date[5..7].parse::<usize>().ok()?,
        date[8..].parse::<u32>().ok()?,
    );
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    (1..=days).contains(&day).then_some((year, month, day))
}

/// "2027-01-01" -> "1 January 2027"
fn human_date(date: &str) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    match parse_date(date) {
        Some((year, month, day)) => format!("{day} {} {year}", MONTHS[month - 1]),
        None => String::new(),
    }
}

/// One file to write or delete, and the message to commit it with.
struct Edit {
    /// Relative to the blog folder, for example `posts/hello.md`.
    path: String,
    /// `None` deletes the file.
    contents: Option<Vec<u8>>,
    message: String,
}

pub struct Blog {
    dir: PathBuf,
    /// `None` when the blog is a plain local folder.
    checkout: Option<Checkout>,
    /// The posts as last loaded, newest first, or why there are none.
    posts: RwLock<Result<Vec<Arc<Post>>, String>>,
    /// Held while the folder is in use, so that two changes never mix.
    busy: Mutex<()>,
}

impl Blog {
    pub fn from_env() -> Self {
        let var = |name: &str| {
            let value = std::env::var(name).unwrap_or_default().trim().to_string();
            (!value.is_empty()).then_some(value)
        };
        let dir = PathBuf::from(var("BLOG_DIR").unwrap_or_else(|| "blog".to_string()));
        let checkout = var("BLOG_REPO").map(|url| {
            Checkout::new(
                &dir,
                &url,
                var("BLOG_AUTHOR").as_deref(),
                var(TOKEN_VAR).is_some(),
            )
        });
        Self::new(dir, checkout)
    }

    pub fn new(dir: PathBuf, checkout: Option<Checkout>) -> Self {
        Self {
            dir,
            checkout,
            posts: RwLock::new(Err("The posts are still loading.".to_string())),
            busy: Mutex::new(()),
        }
    }

    pub fn images_dir(&self) -> PathBuf {
        self.dir.join("images")
    }

    /// Whether changes are saved to GitHub, and not just to a local folder.
    pub fn on_github(&self) -> bool {
        self.checkout.is_some()
    }

    /// Every post including drafts, newest first, or why they can't be loaded.
    pub fn all(&self) -> Result<Vec<Arc<Post>>, String> {
        self.posts
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The posts that visitors may see, newest first. `None` if the posts
    /// could not be loaded.
    pub fn published(&self) -> Option<Vec<Arc<Post>>> {
        let mut posts = self.all().ok()?;
        posts.retain(|post| !post.draft);
        Some(posts)
    }

    pub fn search(&self, query: &str) -> Vec<(Arc<Post>, String)> {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return Vec::new();
        }
        self.published()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|post| {
                let about = format!("{} {} {}", post.title, post.tags.join(" "), post.summary);
                let snippet = matching_snippet(&query, &about, &post.source)?;
                Some((post, snippet))
            })
            .collect()
    }

    /// Fetches the latest posts from GitHub and loads them. May take a while.
    pub fn sync(&self) -> Result<(), String> {
        let _busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        let result = self.update().and_then(|_| self.load());
        if let Err(error) = &result {
            // Posts that loaded earlier stay up.
            let mut posts = self.posts.write().unwrap_or_else(PoisonError::into_inner);
            if posts.is_err() {
                *posts = Err(error.clone());
            }
        }
        result
    }

    /// Saves a post. `opened` is the version that the author started from, or
    /// `None` for a new post.
    pub fn save(&self, post: &Post, opened: Option<&str>) -> Result<(), String> {
        self.change(|| {
            let current = self.read(&post.slug)?;
            if current.as_ref() == Some(post) {
                // Saved before, but the answer never reached the browser.
                return Ok(None);
            }
            let verb = match (&current, opened) {
                (None, None) => "Add",
                (Some(current), Some(opened)) if current.version() == opened => "Update",
                (Some(_), None) => {
                    return Err(format!(
                        "There is already a post at /blog/{}. Choose another address.",
                        post.slug
                    ))
                }
                _ => return Err(CHANGED_SINCE_OPENED.to_string()),
            };
            Ok(Some(Edit {
                path: post_path(&post.slug),
                contents: Some(post.to_file().into_bytes()),
                message: format!("{verb} post: {}", post.title),
            }))
        })
    }

    pub fn delete(&self, slug: &str, opened: &str) -> Result<(), String> {
        self.change(|| match self.read(slug)? {
            None => Ok(None),
            Some(post) if post.version() == opened => Ok(Some(Edit {
                path: post_path(slug),
                contents: None,
                message: format!("Delete post: {}", post.title),
            })),
            Some(_) => Err(CHANGED_SINCE_OPENED.to_string()),
        })
    }

    /// Saves an image under the first free name, and returns that name.
    pub fn add_image(
        &self,
        stem: &str,
        extension: &str,
        contents: Vec<u8>,
    ) -> Result<String, String> {
        let mut name = format!("{stem}.{extension}");
        self.change(|| {
            let mut number = 1;
            while self.images_dir().join(&name).exists() {
                number += 1;
                name = format!("{stem}-{number}.{extension}");
            }
            Ok(Some(Edit {
                path: format!("images/{name}"),
                contents: Some(contents),
                message: format!("Add image: {name}"),
            }))
        })?;
        Ok(name)
    }

    /// Makes one change and publishes it, or leaves everything as it was.
    /// `decide` runs once the folder is up to date with GitHub.
    fn change(&self, decide: impl FnOnce() -> Result<Option<Edit>, String>) -> Result<(), String> {
        let _busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        self.update()?;
        let result = decide().and_then(|edit| edit.map_or(Ok(()), |edit| self.apply(&edit)));
        // Also after a refusal: the update may have brought in newer posts.
        self.load()?;
        result
    }

    fn apply(&self, edit: &Edit) -> Result<(), String> {
        let path = self.dir.join(&edit.path);
        match &edit.contents {
            Some(contents) => write_whole(&path, contents),
            None => fs::remove_file(&path),
        }
        .map_err(|e| format!("Could not write {}: {e}", path.display()))?;

        match &self.checkout {
            Some(checkout) => checkout
                .publish(&edit.path, &edit.message)
                .map_err(|e| format!("GitHub did not take the change: {e}")),
            None => Ok(()),
        }
    }

    fn update(&self) -> Result<(), String> {
        match &self.checkout {
            Some(checkout) => checkout
                .update()
                .map_err(|e| format!("Could not get the posts from GitHub: {e}")),
            None => Ok(()),
        }
    }

    /// Reads one post from disk.
    fn read(&self, slug: &str) -> Result<Option<Post>, String> {
        if !valid_slug(slug) {
            return Ok(None);
        }
        match fs::read_to_string(self.dir.join(post_path(slug))) {
            Ok(text) => Ok(Some(Post::parse(slug, &text))),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("Could not read {}: {e}", post_path(slug))),
        }
    }

    /// Loads every post from disk into memory.
    fn load(&self) -> Result<(), String> {
        let mut posts = Vec::new();
        for slug in slugs(&self.dir.join("posts"))? {
            match self.read(&slug) {
                Ok(Some(post)) => posts.push(Arc::new(post)),
                Ok(None) => {}
                Err(error) => eprintln!("blog: {error}"),
            }
        }
        posts.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| a.slug.cmp(&b.slug)));
        *self.posts.write().unwrap_or_else(PoisonError::into_inner) = Ok(posts);
        Ok(())
    }
}

fn post_path(slug: &str) -> String {
    format!("posts/{slug}.md")
}

/// The slugs of the posts in a folder. No folder yet means no posts.
fn slugs(dir: &FsPath) -> Result<Vec<String>, String> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("Could not read {}: {e}", dir.display())),
    };
    let mut slugs = Vec::new();
    for path in entries.flatten().map(|entry| entry.path()) {
        if path.extension().is_none_or(|extension| extension != "md") {
            continue;
        }
        match path.file_stem().and_then(|stem| stem.to_str()) {
            Some(slug) if valid_slug(slug) => slugs.push(slug.to_string()),
            _ => eprintln!(
                "blog: skipped {}, its name must be lowercase letters, digits and dashes",
                path.display()
            ),
        }
    }
    Ok(slugs)
}

/// Writes a file so that it is never left half written.
fn write_whole(path: &FsPath, contents: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temp = path.with_extension("tmp");
    let result = fs::write(&temp, contents).and_then(|_| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

/// Date and tags, shown under a post's title.
fn meta_line(post: &Post) -> String {
    let mut html = format!(
        "<p class=\"post-meta\"><time datetime=\"{}\">{}</time>",
        escape_html(&post.date),
        human_date(&post.date)
    );
    for tag in &post.tags {
        html.push_str(&format!(
            " <a class=\"tag\" href=\"/blog/tags/{}\">{}</a>",
            url_encode_segment(tag),
            escape_html(tag)
        ));
    }
    html.push_str("</p>");
    html
}

/// Titles, dates, tags and summaries of `posts`. `heading` is the level of
/// the titles, such as `h2`.
pub fn post_list(posts: &[Arc<Post>], heading: &str) -> String {
    posts
        .iter()
        .map(|post| {
            let summary = match post.summary.as_str() {
                "" => String::new(),
                summary => format!("<p>{}</p>", escape_html(summary)),
            };
            format!(
                "<article class=\"result\"><{heading}><a href=\"/blog/{}\">{}</a></{heading}>{}{summary}</article>",
                post.slug,
                escape_html(&post.title),
                meta_line(post),
            )
        })
        .collect()
}

/// The page of one post. `notice` is HTML to show above the title.
pub fn post_page(
    docs: &Docs,
    post: &Post,
    older: Option<&Post>,
    newer: Option<&Post>,
    notice: &str,
) -> String {
    fn link(post: &Post) -> (String, &str) {
        (format!("/blog/{}", post.slug), &post.title)
    }
    let (html, toc) = render_markdown_with_toc(&post.source);
    let content = format!(
        "{notice}<article><h1>{}</h1>{}{html}</article>",
        escape_html(&post.title),
        meta_line(post)
    );
    render_page(
        docs,
        &Page {
            title: &post.title,
            description: Some(post.summary.as_str()).filter(|summary| !summary.is_empty()),
            toc: &toc,
            prev: older.map(link),
            next: newer.map(link),
            content: &content,
            ..Page::default()
        },
    )
}

/// GET /blog
pub async fn index(State(state): State<AppState>) -> Response {
    let Some(posts) = state.blog.published() else {
        return unavailable(&state.docs);
    };
    let list = if posts.is_empty() {
        "<p>No posts yet.</p>".to_string()
    } else {
        post_list(&posts, "h2")
    };
    let content = format!("<h1>Blog</h1>{list}");
    Html(render(&state.docs, "Blog", None, &content)).into_response()
}

/// GET /blog/{slug}
pub async fn post(State(state): State<AppState>, Path(slug): Path<String>) -> Response {
    let Some(posts) = state.blog.published() else {
        return unavailable(&state.docs);
    };
    let Some(index) = posts.iter().position(|post| post.slug == slug) else {
        return not_found(
            &state.docs,
            "There is no blog post at this address. <a href=\"/blog\">See all posts</a>.",
        );
    };
    let newer = index.checked_sub(1).map(|i| &*posts[i]);
    let older = posts.get(index + 1).map(|post| &**post);
    Html(post_page(&state.docs, &posts[index], older, newer, "")).into_response()
}

/// GET /blog/tags/{tag}
pub async fn tag(State(state): State<AppState>, Path(tag): Path<String>) -> Response {
    let Some(mut posts) = state.blog.published() else {
        return unavailable(&state.docs);
    };
    posts.retain(|post| post.tags.contains(&tag));
    if posts.is_empty() {
        return not_found(
            &state.docs,
            "No posts have this tag. <a href=\"/blog\">See all posts</a>.",
        );
    }
    let title = format!("Posts tagged {tag}");
    let content = format!(
        "<h1>{}</h1>{}<p><a href=\"/blog\">All posts</a></p>",
        escape_html(&title),
        post_list(&posts, "h2")
    );
    Html(render(&state.docs, &title, None, &content)).into_response()
}

/// `message` is HTML.
pub fn not_found(docs: &Docs, message: &str) -> Response {
    let content = format!("<h1>404: page not found</h1><p>{message}</p>");
    let page = render(docs, "Not found", None, &content);
    (StatusCode::NOT_FOUND, Html(page)).into_response()
}

fn unavailable(docs: &Docs) -> Response {
    let content = "<h1>Blog</h1><p>The posts can't be loaded right now. \
        Please try again in a minute.</p>";
    let page = render(docs, "Blog", None, content);
    (StatusCode::SERVICE_UNAVAILABLE, Html(page)).into_response()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::git::tests::{commit_as_other, fake_github, sh, write_hook, TempDir};

    pub fn sample(slug: &str, date: &str, draft: bool) -> Post {
        Post {
            slug: slug.to_string(),
            title: format!("Title of {slug}"),
            date: date.to_string(),
            tags: vec!["c++".to_string()],
            summary: "In short".to_string(),
            draft,
            source: "Text".to_string(),
        }
    }

    /// A blog in a plain local folder.
    pub fn local_blog(temp: &TempDir) -> Blog {
        let blog = Blog::new(temp.0.join("local"), None);
        blog.sync().unwrap();
        blog
    }

    fn github_blog(temp: &TempDir) -> Blog {
        let url = fake_github(temp);
        let dir = temp.0.join("blog");
        let checkout = Checkout::new(&dir, &url, Some("Sam <sam@example.com>"), false);
        let blog = Blog::new(dir, Some(checkout));
        blog.sync().unwrap();
        blog
    }

    fn slugs_of(posts: &[Arc<Post>]) -> Vec<&str> {
        posts.iter().map(|post| post.slug.as_str()).collect()
    }

    #[test]
    fn a_post_file_reads_back_unchanged() {
        let post = Post {
            slug: "hello".to_string(),
            title: "Ports: what --- are \"they\"?".to_string(),
            date: "2027-01-01".to_string(),
            tags: vec!["c++".to_string(), "browser-engines".to_string()],
            summary: "A: b, c".to_string(),
            draft: true,
            source: "    mov r0, 1\n\n---\n\ntitle: not front matter\n\nüñí → end".to_string(),
        };
        assert_eq!(Post::parse("hello", &post.to_file()), post);

        let crlf = post.to_file().replace('\n', "\r\n");
        assert_eq!(Post::parse("hello", &crlf), post);

        let empty = Post {
            slug: "empty".to_string(),
            title: "Empty".to_string(),
            ..Post::default()
        };
        assert_eq!(Post::parse("empty", &empty.to_file()), empty);
    }

    #[test]
    fn hand_written_files_are_understood() {
        let post = Post::parse("my-post", "Just text\n");
        assert_eq!(post.title, "my post");
        assert_eq!(post.source, "Just text");
        assert!(!post.draft);
        assert_eq!(Post::parse("a", "---\ndate: Jan 1\n---\nx").date, "");
        assert!(!Post::parse("a", "---\ndraft: false\n---\nx").draft);
        for value in ["true", "yes", "True", ""] {
            let text = format!("---\ndraft: {value}\n---\nx");
            assert!(Post::parse("a", &text).draft, "draft: {value}");
        }
    }

    #[test]
    fn form_text_is_cleaned_up() {
        assert_eq!(clean_source("\r\n\r\n    a\r\nb  \r\n\r\n"), "    a\nb");
        assert_eq!(
            parse_tags(" C++, Browser  engines,c++, ,..,Ünï"),
            ["c++", "browser-engines", "ünï"]
        );
        assert_eq!(slug_from("  Why `samlike` exists! "), "why-samlike-exists");
        assert_eq!(slug_from("Привет"), "");
        assert_eq!(slug_from(&"ab ".repeat(60)).len(), 80);
        assert!(valid_slug(&slug_from(&"abcdefghi ".repeat(60))));
    }

    #[test]
    fn addresses_and_dates_are_checked() {
        for slug in ["a", "why-samlike-exists", "2027-01-01-x"] {
            assert!(valid_slug(slug), "{slug}");
        }
        for slug in [
            "", "images", "tags", "A", "a b", "a_b", "-a", "a-", "a--b", "../a", "a/b", "a.b", "é",
        ] {
            assert!(!valid_slug(slug), "{slug}");
        }
        assert!(!valid_slug(&"a".repeat(81)));

        assert_eq!(human_date("2027-01-01"), "1 January 2027");
        assert_eq!(human_date("2028-02-29"), "29 February 2028");
        for date in [
            "",
            "2027-02-29",
            "2100-02-29",
            "2027-13-01",
            "2027-00-01",
            "2027-01-00",
            "2027-04-31",
            "2027-1-1",
            "2027-+1-01",
            "01/01/2027",
            "2027-01-01 ",
            "2027-01-é",
        ] {
            assert_eq!(parse_date(date), None, "{date}");
        }
    }

    #[test]
    fn posts_are_newest_first_and_drafts_stay_private() {
        let temp = TempDir::new();
        let blog = local_blog(&temp);
        for post in [
            sample("old", "2025-05-05", false),
            sample("new", "2027-01-01", false),
            sample("secret", "2026-01-01", true),
        ] {
            blog.save(&post, None).unwrap();
        }
        assert_eq!(slugs_of(&blog.all().unwrap()), ["new", "secret", "old"]);
        assert_eq!(slugs_of(&blog.published().unwrap()), ["new", "old"]);

        let found = |query| {
            let hits = blog.search(query);
            let slugs = hits.iter().map(|(post, _)| post.slug.clone());
            slugs.collect::<Vec<_>>()
        };
        assert_eq!(found("text"), ["new", "old"]);
        assert_eq!(found(" C++ "), ["new", "old"]);
        assert_eq!(found("title of old"), ["old"]);
        assert!(found("secret").is_empty());
        assert!(found("").is_empty());
    }

    #[test]
    fn newer_work_is_never_overwritten() {
        let temp = TempDir::new();
        let blog = local_blog(&temp);
        let first = sample("a", "2027-01-01", true);
        blog.save(&first, None).unwrap();

        let mut other = first.clone();
        other.title = "Another post".to_string();
        let error = blog.save(&other, None).unwrap_err();
        assert!(error.contains("already a post"), "{error}");

        // Two tabs open the same version, and both save.
        let opened = first.version();
        let mut tab_one = first.clone();
        tab_one.source = "One".to_string();
        blog.save(&tab_one, Some(&opened)).unwrap();
        let mut tab_two = first.clone();
        tab_two.source = "Two".to_string();
        let error = blog.save(&tab_two, Some(&opened)).unwrap_err();
        assert!(error.contains("after you opened it"), "{error}");
        assert_eq!(blog.all().unwrap()[0].source, "One");
        assert!(blog.delete("a", &opened).is_err());

        // Sending the same save twice is fine.
        blog.save(&tab_one, Some(&opened)).unwrap();

        blog.delete("a", &tab_one.version()).unwrap();
        assert!(blog.all().unwrap().is_empty());
        assert!(blog.save(&tab_two, Some(&opened)).is_err());
    }

    #[test]
    fn images_get_free_names() {
        let temp = TempDir::new();
        let blog = local_blog(&temp);
        let add = || blog.add_image("image", "png", b"x".to_vec()).unwrap();
        assert_eq!(add(), "image.png");
        assert_eq!(add(), "image-2.png");
        assert_eq!(add(), "image-3.png");
        assert!(blog.images_dir().join("image-3.png").is_file());
    }

    #[test]
    fn changes_reach_github_and_survive_a_new_server() {
        let temp = TempDir::new();
        let blog = github_blog(&temp);
        let post = sample("hello", "2027-01-01", false);
        blog.save(&post, None).unwrap();
        blog.add_image("photo", "jpg", b"x".to_vec()).unwrap();

        // The server's disk is wiped, and it starts again.
        let dir = temp.0.join("blog");
        fs::remove_dir_all(&dir).unwrap();
        let url = temp.0.join("github.git");
        let checkout = Checkout::new(&dir, url.to_str().unwrap(), None, false);
        let restarted = Blog::new(dir.clone(), Some(checkout));
        restarted.sync().unwrap();
        assert_eq!(*restarted.published().unwrap()[0], post);
        assert!(dir.join("images/photo.jpg").is_file());
        assert_eq!(
            sh(&url, &["log", "--format=%s", "main"]),
            "Add image: photo.jpg\nAdd post: Title of hello\nEdit on GitHub"
        );
    }

    #[test]
    fn a_failed_save_changes_nothing() {
        let temp = TempDir::new();
        let blog = github_blog(&temp);
        let post = sample("hello", "2027-01-01", false);
        blog.save(&post, None).unwrap();

        let hook = temp.0.join("github.git/hooks/pre-receive");
        write_hook(&hook, "echo 'token expired' >&2; exit 1");
        let mut edited = post.clone();
        edited.source = "Edited".to_string();
        let error = blog.save(&edited, Some(&post.version())).unwrap_err();
        assert!(error.contains("token expired"), "{error}");
        assert_eq!(*blog.all().unwrap()[0], post);

        fs::remove_file(hook).unwrap();
        blog.save(&edited, Some(&post.version())).unwrap();
        assert_eq!(*blog.all().unwrap()[0], edited);
    }

    #[test]
    fn edits_made_on_github_are_noticed() {
        let temp = TempDir::new();
        let blog = github_blog(&temp);
        let post = sample("hello", "2027-01-01", false);
        blog.save(&post, None).unwrap();

        sh(&temp.0.join("other"), &["pull", "--quiet"]);
        let mut theirs = post.clone();
        theirs.source = "Edited on GitHub".to_string();
        commit_as_other(&temp, "posts/hello.md", &theirs.to_file());

        let mut mine = post.clone();
        mine.source = "Edited here".to_string();
        assert!(blog.save(&mine, Some(&post.version())).is_err());
        // The refusal also shows the author the newer text.
        assert_eq!(*blog.all().unwrap()[0], theirs);
    }

    #[test]
    fn posts_stay_up_when_github_is_down() {
        let temp = TempDir::new();
        let url = fake_github(&temp);
        let (dir, away) = (temp.0.join("blog"), temp.0.join("away.git"));
        let blog = Blog::new(dir.clone(), Some(Checkout::new(&dir, &url, None, false)));

        fs::rename(&url, &away).unwrap();
        blog.sync().unwrap_err();
        assert!(blog.published().is_none());
        assert!(blog.all().unwrap_err().contains("Could not get the posts"));

        fs::rename(&away, &url).unwrap();
        blog.sync().unwrap();
        assert!(blog.published().unwrap().is_empty());

        fs::rename(&url, &away).unwrap();
        blog.sync().unwrap_err();
        assert!(blog.published().is_some());
    }
}
