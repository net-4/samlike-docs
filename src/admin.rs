//! The blog editor at `/admin`: write, preview, publish and delete posts.
//!
//! There is one author, who logs in with `ADMIN_PASSWORD`. Without a good
//! enough password, none of these pages exist.

use crate::blog::{clean_source, not_found, parse_tags, post_page, slug_from, Blog, Post};
use crate::git::TOKEN_VAR;
use crate::layout::{escape_html, render};
use crate::routes::{AppState, ServerState};
use axum::extract::multipart::MultipartError;
use axum::extract::{DefaultBodyLimit, Multipart, Path, Query, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode};
use axum::middleware::{from_fn_with_state, Next};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Form, Router};
use axum_extra::extract::cookie::{Cookie, Key, SignedCookieJar};
use std::collections::HashMap;
use std::path::Path as FsPath;
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

const COOKIE: &str = "samlike_admin";
const LOGIN_PATH: &str = "/admin/login";
const LOGIN_SECONDS: u64 = 30 * 24 * 60 * 60;
const ATTEMPTS_PER_MINUTE: u32 = 10;
pub const MIN_PASSWORD_LENGTH: usize = 12;

const MAX_IMAGE_BYTES: usize = 2 * 1024 * 1024;

type Fields = HashMap<String, String>;

pub fn router(state: AppState) -> Router<AppState> {
    // The upload also has room for the form around the image.
    let upload_limit = DefaultBodyLimit::max(MAX_IMAGE_BYTES + 64 * 1024);
    Router::new()
        .route("/admin", get(list))
        .route(LOGIN_PATH, get(login_page).post(log_in))
        .route("/admin/logout", post(log_out))
        .route("/admin/new", get(new_post).post(create))
        .route("/admin/edit/{slug}", get(edit).post(update))
        .route("/admin/delete/{slug}", post(delete))
        .route("/admin/preview", post(preview))
        .route("/admin/images", post(upload_image).layer(upload_limit))
        .route_layer(from_fn_with_state(state, guard))
}

pub struct Login {
    password: String,
    /// Signs the login cookie.
    key: Key,
    /// The current minute, and the number of attempts made in it.
    attempts: Mutex<(u64, u32)>,
}

impl Login {
    pub fn from_env() -> Option<Self> {
        let var = |name| std::env::var(name).unwrap_or_default();
        Self::new(&var("ADMIN_PASSWORD"), &var(TOKEN_VAR))
    }

    /// `None` if the password is missing or too short.
    pub fn new(password: &str, token: &str) -> Option<Self> {
        let password = password.trim();
        if password.chars().count() < MIN_PASSWORD_LENGTH {
            return None;
        }
        // The key comes from the secrets, so logins survive a restart, and
        // changing either secret ends them all.
        let secret = format!("samlike blog login, version 1\n{password}\n{token}");
        Some(Self {
            password: password.to_string(),
            key: Key::derive_from(secret.as_bytes()),
            attempts: Mutex::new((0, 0)),
        })
    }

    /// Counts one attempt. `false` once there were too many this minute.
    fn may_try(&self, now: u64) -> bool {
        let mut attempts = self.attempts.lock().unwrap_or_else(PoisonError::into_inner);
        if attempts.0 != now / 60 {
            *attempts = (now / 60, 0);
        }
        attempts.1 += 1;
        attempts.1 <= ATTEMPTS_PER_MINUTE
    }

    /// Compares every character, so the time taken says nothing about them.
    fn is_password(&self, given: &str) -> bool {
        let (given, password) = (given.trim().as_bytes(), self.password.as_bytes());
        given.len() == password.len()
            && given.iter().zip(password).fold(0, |d, (a, b)| d | (a ^ b)) == 0
    }

    /// A cookie that says until when its owner is logged in.
    fn cookie(&self, now: u64, https: bool) -> SignedCookieJar {
        let cookie = Cookie::parse(format!(
            "{COOKIE}={}; Path=/admin; Max-Age={LOGIN_SECONDS}; HttpOnly; SameSite=Strict{}",
            now + LOGIN_SECONDS,
            if https { "; Secure" } else { "" }
        ))
        .expect("a valid cookie");
        SignedCookieJar::new(self.key.clone()).add(cookie)
    }

    fn is_logged_in(&self, headers: &HeaderMap, now: u64) -> bool {
        SignedCookieJar::from_headers(headers, self.key.clone())
            .get(COOKIE)
            .and_then(|cookie| cookie.value().parse::<u64>().ok())
            .is_some_and(|until| until > now)
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}

/// Runs before every admin page, so that none of them can skip the login.
async fn guard(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let mut response = match refusal(&state, &request) {
        Some(refusal) => refusal,
        None => next.run(request).await,
    };
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// The answer to a request that may not see the page it asks for.
fn refusal(state: &ServerState, request: &Request) -> Option<Response> {
    let Some(login) = &state.login else {
        return Some(not_found(&state.docs, "There is nothing at this address."));
    };
    let headers = request.headers();
    let reads = matches!(*request.method(), Method::GET | Method::HEAD);

    // Browsers say which site a request comes from. Other sites may link
    // here, but not send forms.
    let site = headers.get("sec-fetch-site");
    if !reads && site.is_some_and(|site| site == "cross-site" || site == "same-site") {
        let text = "<p>This form was sent from another website.</p>";
        return Some(message(state, StatusCode::FORBIDDEN, "Not allowed", text));
    }
    if request.uri().path() == LOGIN_PATH || login.is_logged_in(headers, now()) {
        return None;
    }
    if reads {
        return Some(Redirect::to(LOGIN_PATH).into_response());
    }
    let text = "<p>You are logged out, so nothing was saved. \
        <a href=\"/admin/login\">Log in</a> and open the post again: \
        this browser still has your unsaved text.</p>";
    Some(message(state, StatusCode::FORBIDDEN, "Not saved", text))
}

/// A page with only a title and some HTML.
fn message(state: &ServerState, status: StatusCode, title: &str, html: &str) -> Response {
    let content = format!("<h1>{}</h1>{html}", escape_html(title));
    let page = render(&state.docs, title, None, &content);
    (status, Html(page)).into_response()
}

fn error_banner(error: &str) -> String {
    format!(
        "<p class=\"banner error\" role=\"alert\">{}</p>",
        escape_html(error)
    )
}

/// Does work that may wait for GitHub, away from the threads that answer
/// requests. It carries on even if the browser goes away.
async fn work<T: Send + 'static>(
    state: &ServerState,
    job: impl FnOnce(&Blog) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let blog = state.blog.clone();
    tokio::task::spawn_blocking(move || job(&blog))
        .await
        .unwrap_or_else(|_| Err("Something went wrong on the server.".to_string()))
}

// ---- Logging in and out ----

fn login_form(state: &ServerState, status: StatusCode, banner: &str) -> Response {
    let form = format!(
        r#"{banner}<form class="editor" method="post" action="/admin/login">
<label for="password">Password</label>
<input id="password" name="password" type="password" autocomplete="current-password" required autofocus>
<p class="actions"><button class="button" type="submit">Log in</button></p>
</form>"#
    );
    message(state, status, "Log in", &form)
}

async fn login_page(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let login = state.login.as_ref();
    if login.is_some_and(|login| login.is_logged_in(&headers, now())) {
        return Redirect::to("/admin").into_response();
    }
    login_form(&state, StatusCode::OK, "")
}

async fn log_in(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<Fields>,
) -> Response {
    let Some(login) = &state.login else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if !login.may_try(now()) {
        let banner = error_banner("Too many attempts. Wait a minute, then try again.");
        return login_form(&state, StatusCode::TOO_MANY_REQUESTS, &banner);
    }
    if !login.is_password(form.get("password").map_or("", String::as_str)) {
        let banner = error_banner("Wrong password.");
        return login_form(&state, StatusCode::FORBIDDEN, &banner);
    }
    // Render handles HTTPS in front of the server, and says so here.
    let https = headers
        .get("x-forwarded-proto")
        .is_some_and(|proto| proto == "https");
    (login.cookie(now(), https), Redirect::to("/admin")).into_response()
}

async fn log_out() -> Response {
    let cookie = format!("{COOKIE}=; Path=/admin; Max-Age=0; HttpOnly; SameSite=Strict");
    ([(header::SET_COOKIE, cookie)], Redirect::to(LOGIN_PATH)).into_response()
}

// ---- The list of posts ----

async fn list(State(state): State<AppState>, Query(params): Query<Fields>) -> Response {
    // Picks up posts that were edited on GitHub.
    let problem = work(&state, |blog| blog.sync()).await.err();
    let mut content = String::new();
    if let Some(problem) = &problem {
        content.push_str(&error_banner(problem));
    }
    if params.contains_key("deleted") {
        content.push_str("<p class=\"banner\" role=\"status\">The post was deleted.</p>");
    }
    if !state.blog.on_github() {
        content.push_str(
            "<p class=\"banner\">Posts are saved in a folder on this computer, not on GitHub, \
             because <code>BLOG_REPO</code> is not set.</p>",
        );
    }

    if let Ok(posts) = state.blog.all() {
        content.push_str("<p><a class=\"button\" href=\"/admin/new\">New post</a></p>");
        if posts.is_empty() {
            content.push_str("<p>No posts yet.</p>");
        } else {
            content.push_str(
                "<table><thead><tr><th>Title</th><th>Date</th><th>Status</th></tr></thead><tbody>",
            );
            for post in &posts {
                let status = if post.draft {
                    "Draft".to_string()
                } else {
                    format!("<a href=\"/blog/{}\">Published</a>", post.slug)
                };
                content.push_str(&format!(
                    "<tr><td><a href=\"/admin/edit/{}\">{}</a></td><td class=\"post-date\">{}</td><td>{status}</td></tr>",
                    post.slug,
                    escape_html(&post.title),
                    escape_html(&post.date),
                ));
            }
            content.push_str("</tbody></table>");
        }
    }
    content.push_str(
        "<form class=\"editor\" method=\"post\" action=\"/admin/logout\">\
         <button class=\"button ghost\" type=\"submit\">Log out</button></form>",
    );
    message(&state, StatusCode::OK, "Your posts", &content)
}

// ---- The editor ----

/// The form for writing a post. `opened` is the saved version that the text
/// is based on, or `None` for a new post. `banner` is HTML.
fn editor(state: &ServerState, post: &Post, opened: Option<&str>, banner: &str) -> String {
    let published = state.blog.published().unwrap_or_default();
    let live = opened.is_some() && published.iter().any(|other| other.slug == post.slug);

    let (heading, action) = match opened {
        None => ("New post", "/admin/new".to_string()),
        Some(_) => ("Edit post", format!("/admin/edit/{}", post.slug)),
    };
    let address = match opened {
        None => format!(
            r#"<label for="slug">Address</label>
<div class="address"><span>/blog/</span><input id="slug" name="slug" value="{}" maxlength="80" pattern="[a-z0-9]+(-[a-z0-9]+)*" title="Lowercase letters, digits and single dashes" autocomplete="off" spellcheck="false"></div>
<p class="hint">Made from the title unless you change it. It can't be changed after the first save.</p>"#,
            escape_html(&post.slug)
        ),
        Some(_) if live => format!(
            "<p>Published at <a href=\"/blog/{0}\">/blog/{0}</a></p>",
            escape_html(&post.slug)
        ),
        Some(_) => format!(
            "<p>Draft. Its address will be /blog/{}</p>",
            escape_html(&post.slug)
        ),
    };
    // Pressing Enter in a field uses the first button, so that one never
    // changes who can see the post.
    let buttons = if live {
        r#"<button class="button" type="submit" name="draft" value="false">Save changes</button>
<button class="button ghost" type="submit" name="draft" value="true">Unpublish</button>"#
    } else {
        r#"<button class="button ghost" type="submit" name="draft" value="true">Save draft</button>
<button class="button" type="submit" name="draft" value="false">Publish</button>"#
    };
    let delete = match opened {
        None => String::new(),
        Some(opened) => format!(
            r#"<details class="editor"><summary>Delete this post</summary>
<form method="post" action="/admin/delete/{}"><input type="hidden" name="opened" value="{}">
<p>The post disappears from the site straight away. {}</p>
<p class="actions"><button class="button danger" type="submit">Delete post</button></p></form></details>"#,
            escape_html(&post.slug),
            escape_html(opened),
            if state.blog.on_github() {
                "Its text stays in the history of the GitHub repository."
            } else {
                "This can't be undone."
            }
        ),
    };

    let content = format!(
        r#"<p><a href="/admin">← Your posts</a></p>
<h1>{heading}</h1>{banner}
<form id="post-form" class="editor" method="post" action="{action}">
<input type="hidden" name="opened" value="{opened}">
<label for="title">Title</label>
<input id="title" name="title" value="{title}" maxlength="200" required>
{address}
<label for="date">Date</label>
<input id="date" name="date" type="date" value="{date}" required>
<label for="tags">Tags</label>
<input id="tags" name="tags" value="{tags}" placeholder="assembler, c++">
<p class="hint">Separate tags with commas.</p>
<label for="summary">Summary</label>
<input id="summary" name="summary" value="{summary}" maxlength="300">
<p class="hint">A sentence or two for the list of posts and for search engines.</p>
<label for="body">Text</label>
<textarea id="body" name="body" rows="24">
{body}</textarea>
<p class="hint">Markdown. The title is added for you, so start sections with <code>##</code>. Code blocks can be marked <code>asm</code>, <code>c</code>, <code>sh</code> or <code>mermaid</code>.</p>
<div id="image-row" hidden>
<label for="image">Add an image</label>
<input id="image" type="file" accept="image/png,image/jpeg,image/gif,image/webp">
<p class="hint">You can also paste an image into the text. PNG, JPEG, GIF or WebP; large photos and screenshots are made smaller. An image is public as soon as it is uploaded, even if the post is a draft.</p>
<p id="image-status" role="status"></p>
</div>
<p class="actions">{buttons}
<button class="button ghost" type="submit" formaction="/admin/preview" formtarget="_blank" formnovalidate>Preview</button></p>
</form>
{delete}
<script src="/static/editor.js?v=1" defer></script>"#,
        action = escape_html(&action),
        opened = escape_html(opened.unwrap_or("")),
        title = escape_html(&post.title),
        date = escape_html(&post.date),
        tags = escape_html(&post.tags.join(", ")),
        summary = escape_html(&post.summary),
        body = escape_html(&post.source),
    );
    render(&state.docs, heading, None, &content)
}

/// The post as typed into the form. `slug` is `None` for a new post.
fn post_from_form(form: &Fields, slug: Option<String>) -> Post {
    let field = |name: &str| form.get(name).map_or("", String::as_str);
    // Line breaks in these would end up as extra lines of front matter.
    let line = |name: &str| field(name).split_whitespace().collect::<Vec<_>>().join(" ");
    let title = line("title");
    let slug = slug.unwrap_or_else(|| match line("slug") {
        slug if slug.is_empty() => slug_from(&title),
        slug => slug,
    });
    Post {
        slug,
        title,
        date: line("date"),
        tags: parse_tags(field("tags")),
        summary: line("summary"),
        draft: field("draft") != "false",
        source: clean_source(field("body")),
    }
}

async fn new_post(State(state): State<AppState>) -> Html<String> {
    Html(editor(&state, &Post::default(), None, ""))
}

async fn edit(
    State(state): State<AppState>,
    Path(slug): Path<String>,
    Query(params): Query<Fields>,
) -> Response {
    let posts = match state.blog.all() {
        Ok(posts) => posts,
        Err(error) => {
            let status = StatusCode::SERVICE_UNAVAILABLE;
            return message(&state, status, "Edit post", &error_banner(&error));
        }
    };
    let Some(post) = posts.iter().find(|post| post.slug == slug) else {
        return not_found(
            &state.docs,
            "There is no post with this address. <a href=\"/admin\">See your posts</a>.",
        );
    };
    let banner = match (params.contains_key("saved"), post.draft) {
        (false, _) => String::new(),
        (true, true) => "<p class=\"banner\" role=\"status\">Draft saved. \
             Only you can see it.</p>"
            .to_string(),
        (true, false) => format!(
            "<p class=\"banner\" role=\"status\">Saved. Everyone can read it at \
             <a href=\"/blog/{0}\">/blog/{0}</a>.</p>",
            post.slug
        ),
    };
    Html(editor(&state, post, Some(&post.version()), &banner)).into_response()
}

async fn create(State(state): State<AppState>, Form(form): Form<Fields>) -> Response {
    save(&state, post_from_form(&form, None), None).await
}

async fn update(
    State(state): State<AppState>,
    Path(slug): Path<String>,
    Form(form): Form<Fields>,
) -> Response {
    let opened = form.get("opened").cloned().unwrap_or_default();
    save(&state, post_from_form(&form, Some(slug)), Some(opened)).await
}

async fn save(state: &ServerState, post: Post, opened: Option<String>) -> Response {
    let result = match post.check() {
        Ok(()) => {
            let (post, opened) = (post.clone(), opened.clone());
            work(state, move |blog| blog.save(&post, opened.as_deref())).await
        }
        Err(problem) => Err(problem),
    };
    match result {
        // The editor's script drops its copy of the text when it sees "saved".
        Ok(()) => {
            let saved = if opened.is_some() {
                "saved"
            } else {
                "saved=new"
            };
            Redirect::to(&format!("/admin/edit/{}?{saved}", post.slug)).into_response()
        }
        // Back to the editor, with the text still in it.
        Err(error) => {
            let banner = error_banner(&format!("Not saved. {error}"));
            let page = editor(state, &post, opened.as_deref(), &banner);
            (StatusCode::UNPROCESSABLE_ENTITY, Html(page)).into_response()
        }
    }
}

async fn delete(
    State(state): State<AppState>,
    Path(slug): Path<String>,
    Form(form): Form<Fields>,
) -> Response {
    let opened = form.get("opened").cloned().unwrap_or_default();
    match work(&state, move |blog| blog.delete(&slug, &opened)).await {
        Ok(()) => Redirect::to("/admin?deleted").into_response(),
        Err(error) => {
            let text = format!(
                "{}<p><a href=\"/admin\">Your posts</a></p>",
                error_banner(&error)
            );
            message(
                &state,
                StatusCode::UNPROCESSABLE_ENTITY,
                "Not deleted",
                &text,
            )
        }
    }
}

/// Shows the text in the form as it would look on the site.
async fn preview(State(state): State<AppState>, Form(form): Form<Fields>) -> Html<String> {
    let mut post = post_from_form(&form, None);
    if post.title.is_empty() {
        post.title = "Untitled".to_string();
    }
    let notice = "<p class=\"banner\">Preview. This is not saved, and only you can see it.</p>";
    Html(post_page(&state.docs, &post, None, None, notice))
}

/// Saves an image and answers with its address, or with what went wrong, as
/// plain text for the editor's script.
async fn upload_image(
    State(state): State<AppState>,
    mut form: Multipart,
) -> Result<(StatusCode, String), (StatusCode, String)> {
    let problem = |status, text: &str| (status, text.to_string());
    let too_large = || problem(StatusCode::PAYLOAD_TOO_LARGE, "Images can be up to 2 MB.");
    let cut_short = |error: MultipartError| match error.status() {
        StatusCode::PAYLOAD_TOO_LARGE => too_large(),
        status => problem(
            status,
            "The image did not arrive in full. Please try again.",
        ),
    };

    let image = form.next_field().await.map_err(cut_short)?;
    let image = image.ok_or_else(|| problem(StatusCode::BAD_REQUEST, "No image was sent."))?;
    let name = image.file_name().unwrap_or("").to_string();
    let bytes = image.bytes().await.map_err(cut_short)?;
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(too_large());
    }
    let extension = image_type(&bytes).ok_or_else(|| {
        problem(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "Only PNG, JPEG, GIF and WebP images can be added.",
        )
    })?;

    let stem = FsPath::new(&name).file_stem().and_then(|s| s.to_str());
    let stem = match slug_from(stem.unwrap_or("")) {
        stem if stem.is_empty() => "image".to_string(),
        stem => stem,
    };
    let saved = work(&state, move |blog| {
        blog.add_image(&stem, extension, bytes.to_vec())
    });
    match saved.await {
        Ok(name) => Ok((StatusCode::CREATED, format!("/blog/images/{name}"))),
        Err(error) => Err((StatusCode::BAD_GATEWAY, error)),
    }
}

/// File extension for the image types that browsers show, going by the
/// contents and not by the name.
fn image_type(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n', ..] => Some("png"),
        [0xff, 0xd8, 0xff, ..] => Some("jpg"),
        [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => Some("gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("webp"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blog::tests::{local_blog, sample};
    use crate::docs::Docs;
    use crate::git::tests::TempDir;
    use axum::body::Body;
    use std::sync::Arc;
    use tower::ServiceExt;

    const PASSWORD: &str = "correct horse battery";
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nrest of the image";

    struct Site {
        state: AppState,
        app: Router,
        _temp: TempDir,
    }

    impl Site {
        fn new(login: Option<Login>) -> Self {
            let temp = TempDir::new();
            let state = Arc::new(ServerState {
                docs: Docs::load().unwrap(),
                repo_root: temp.0.join("samlike"),
                blog: Arc::new(local_blog(&temp)),
                login,
            });
            Self {
                app: crate::routes::router(state.clone()),
                state,
                _temp: temp,
            }
        }

        async fn send(&self, request: Request) -> (StatusCode, HeaderMap, String) {
            let response = self.app.clone().oneshot(request).await.unwrap();
            let (status, headers) = (response.status(), response.headers().clone());
            let body = axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .unwrap();
            (status, headers, String::from_utf8_lossy(&body).into_owned())
        }

        async fn get(&self, path: &str, cookie: &str) -> (StatusCode, HeaderMap, String) {
            let request = Request::get(path).header("cookie", cookie);
            self.send(request.body(Body::empty()).unwrap()).await
        }

        async fn post(&self, path: &str, cookie: &str, body: &str) -> (StatusCode, String, String) {
            let request = Request::post(path)
                .header("cookie", cookie)
                .header("content-type", "application/x-www-form-urlencoded")
                .header("sec-fetch-site", "same-origin")
                .body(Body::from(body.to_string()))
                .unwrap();
            let (status, headers, body) = self.send(request).await;
            let location = headers.get("location").map(|v| v.to_str().unwrap());
            (status, location.unwrap_or("").to_string(), body)
        }

        async fn upload(&self, cookie: &str, name: &str, image: &[u8]) -> (StatusCode, String) {
            let mut body = format!(
                "--XX\r\ncontent-disposition: form-data; name=\"image\"; filename=\"{name}\"\r\n\r\n"
            )
            .into_bytes();
            body.extend_from_slice(image);
            body.extend_from_slice(b"\r\n--XX--\r\n");
            let request = Request::post("/admin/images")
                .header("cookie", cookie)
                .header("content-type", "multipart/form-data; boundary=XX")
                .body(Body::from(body))
                .unwrap();
            let (status, _, text) = self.send(request).await;
            (status, text)
        }

        /// The `cookie` header of a browser that logged in at `time`.
        fn cookie_from(&self, time: u64) -> String {
            cookie_of(self.state.login.as_ref().unwrap(), time)
        }
    }

    fn cookie_of(login: &Login, time: u64) -> String {
        let response = (login.cookie(time, false), "").into_response();
        let cookie = response.headers()["set-cookie"].to_str().unwrap();
        cookie.split(';').next().unwrap().to_string()
    }

    fn login() -> Option<Login> {
        Login::new(PASSWORD, "token")
    }

    #[tokio::test]
    async fn every_admin_page_needs_a_login() {
        let site = Site::new(login());
        let post = sample("hello", "2027-01-01", true);
        site.state.blog.save(&post, None).unwrap();

        for path in ["/admin", "/admin/new", "/admin/edit/hello"] {
            let (status, headers, body) = site.get(path, "").await;
            assert_eq!(status, StatusCode::SEE_OTHER, "{path}");
            assert_eq!(headers["location"], "/admin/login", "{path}");
            assert_eq!(headers["cache-control"], "no-store", "{path}");
            assert!(body.is_empty(), "{path}");
        }
        let form = format!(
            "title=x&slug=x&date=2027-01-01&body=x&draft=false&opened={}",
            post.version()
        );
        for path in [
            "/admin/logout",
            "/admin/new",
            "/admin/edit/hello",
            "/admin/delete/hello",
            "/admin/preview",
        ] {
            let (status, _, body) = site.post(path, "", &form).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{path}");
            assert!(body.contains("nothing was saved"), "{path}");
        }
        let (status, _) = site.upload("", "a.png", PNG).await;
        assert_eq!(status, StatusCode::FORBIDDEN);

        let posts = site.state.blog.all().unwrap();
        assert_eq!(posts.len(), 1);
        assert_eq!(*posts[0], post);
        assert!(!site.state.blog.images_dir().exists());
    }

    #[tokio::test]
    async fn there_is_no_admin_without_a_good_password() {
        assert!(Login::new("", "token").is_none());
        assert!(Login::new("elevenchars", "token").is_none());
        assert!(Login::new("   short      ", "").is_none());
        assert!(Login::new("twelve chars", "").is_some());

        let site = Site::new(None);
        for path in ["/admin", "/admin/login", "/admin/new"] {
            let (status, _, _) = site.get(path, "").await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
        }
        let (status, _, _) = site.post("/admin/login", "", "password=").await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn logging_in_and_out() {
        let site = Site::new(login());
        let (status, _, body) = site.post("/admin/login", "", "password=wrong").await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert!(body.contains("Wrong password"));

        let request = Request::post("/admin/login")
            .header("content-type", "application/x-www-form-urlencoded")
            .header("x-forwarded-proto", "https")
            .body(Body::from("password=correct+horse+battery"))
            .unwrap();
        let (status, headers, _) = site.send(request).await;
        assert_eq!(status, StatusCode::SEE_OTHER);
        assert_eq!(headers["location"], "/admin");
        let set_cookie = headers["set-cookie"].to_str().unwrap();
        for part in [
            "HttpOnly",
            "SameSite=Strict",
            "Secure",
            "Path=/admin",
            "Max-Age=2592000",
        ] {
            assert!(set_cookie.contains(part), "{part} in {set_cookie}");
        }

        let cookie = set_cookie.split(';').next().unwrap();
        let (status, _, body) = site.get("/admin", cookie).await;
        assert_eq!(status, StatusCode::OK);
        assert!(body.contains("New post"));
        let (status, _, _) = site.get("/admin/login", cookie).await;
        assert_eq!(status, StatusCode::SEE_OTHER);

        let (status, location, _) = site.post("/admin/logout", cookie, "").await;
        assert_eq!(
            (status, location.as_str()),
            (StatusCode::SEE_OTHER, LOGIN_PATH)
        );
    }

    #[tokio::test]
    async fn bad_cookies_are_refused() {
        let site = Site::new(login());
        let good = site.cookie_from(now());
        assert_eq!(site.get("/admin", &good).await.0, StatusCode::OK);

        let expired = site.cookie_from(now() - LOGIN_SECONDS - 1);
        let later = format!("{}", now() + 10 * LOGIN_SECONDS);
        let until = format!("{}", now() + LOGIN_SECONDS);
        let extended = good.replace(&until, &later);
        assert_ne!(extended, good);
        let unsigned = format!("{COOKIE}={later}");
        let other_password = cookie_of(&Login::new("another password", "token").unwrap(), now());
        let other_token = cookie_of(&Login::new(PASSWORD, "new token").unwrap(), now());
        for cookie in [expired, extended, unsigned, other_password, other_token] {
            let (status, _, _) = site.get("/admin", &cookie).await;
            assert_eq!(status, StatusCode::SEE_OTHER, "{cookie}");
        }
    }

    #[tokio::test]
    async fn guessing_is_slowed_down() {
        let login = login().unwrap();
        for _ in 0..ATTEMPTS_PER_MINUTE {
            assert!(login.may_try(600));
        }
        assert!(!login.may_try(601));
        assert!(!login.may_try(659));
        assert!(login.may_try(660));

        let site = Site::new(Some(login));
        // Use up two minutes' worth, in case a new minute starts in between.
        for _ in 0..2 * ATTEMPTS_PER_MINUTE {
            site.post("/admin/login", "", "password=wrong").await;
        }
        let form = "password=correct+horse+battery";
        let (status, _, _) = site.post("/admin/login", "", form).await;
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    }

    #[tokio::test]
    async fn forms_from_other_sites_are_refused() {
        let site = Site::new(login());
        for from in ["cross-site", "same-site"] {
            let request = Request::post("/admin/new")
                .header("cookie", site.cookie_from(now()))
                .header("content-type", "application/x-www-form-urlencoded")
                .header("sec-fetch-site", from)
                .body(Body::from("title=x&date=2027-01-01&draft=false"))
                .unwrap();
            assert_eq!(site.send(request).await.0, StatusCode::FORBIDDEN, "{from}");
        }
        assert!(site.state.blog.all().unwrap().is_empty());
    }

    #[tokio::test]
    async fn from_draft_to_published_to_deleted() {
        let site = Site::new(login());
        let cookie = site.cookie_from(now());
        let text = "title=Hello+%3Cworld%3E%0D%0Adraft%3A+false&slug=&date=2027-01-01\
            &tags=C%2B%2B&summary=Short&body=%23%23+Part+one%0D%0A%0D%0Aneedle";

        let (status, _, body) = site.post("/admin/preview", &cookie, text).await;
        assert_eq!(status, StatusCode::OK);
        assert!(body.contains("<h2 id=\"part-one\">Part one</h2>"));
        assert!(body.contains("Hello &lt;world&gt; draft: false"));
        assert!(site.state.blog.all().unwrap().is_empty());

        // A line break in the title can't smuggle in "draft: false".
        let draft = format!("{text}&draft=true");
        let (status, location, _) = site.post("/admin/new", &cookie, &draft).await;
        assert_eq!(status, StatusCode::SEE_OTHER);
        assert_eq!(location, "/admin/edit/hello-world-draft-false?saved=new");

        let address = "/blog/hello-world-draft-false";
        assert_eq!(site.get(address, "").await.0, StatusCode::NOT_FOUND);
        assert_eq!(
            site.get("/blog/tags/c%2B%2B", "").await.0,
            StatusCode::NOT_FOUND
        );
        for path in ["/", "/blog", "/search?q=needle"] {
            let (status, _, body) = site.get(path, "").await;
            assert_eq!(status, StatusCode::OK, "{path}");
            assert!(!body.contains("Hello &lt;world&gt;"), "{path}");
        }

        let (_, _, page) = site.get(&location, &cookie).await;
        assert!(page.contains("Draft saved"));
        let opened = site.state.blog.all().unwrap()[0].version();
        assert!(page.contains(&format!("name=\"opened\" value=\"{opened}\"")));

        let publish = format!("{text}&draft=false&opened={opened}");
        let edit = "/admin/edit/hello-world-draft-false";
        let (status, location, _) = site.post(edit, &cookie, &publish).await;
        assert_eq!(status, StatusCode::SEE_OTHER);
        assert_eq!(location, format!("{edit}?saved"));
        for path in [
            address,
            "/blog/tags/c%2B%2B",
            "/",
            "/blog",
            "/search?q=needle",
        ] {
            let (status, _, body) = site.get(path, "").await;
            assert_eq!(status, StatusCode::OK, "{path}");
            assert!(body.contains("Hello &lt;world&gt;"), "{path}");
        }
        let (_, _, body) = site.get(address, "").await;
        assert!(body.contains("<meta name=\"description\" content=\"Short\">"));
        assert!(body.contains("On this page"));

        let opened = site.state.blog.all().unwrap()[0].version();
        let form = format!("opened={opened}");
        let path = "/admin/delete/hello-world-draft-false";
        let (status, location, _) = site.post(path, &cookie, &form).await;
        assert_eq!(
            (status, location.as_str()),
            (StatusCode::SEE_OTHER, "/admin?deleted")
        );
        assert_eq!(site.get(address, "").await.0, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn a_refused_save_keeps_the_text() {
        let site = Site::new(login());
        let cookie = site.cookie_from(now());
        for (form, problem) in [
            (
                "title=&date=2027-01-01&body=%3Cb%3Eprecious",
                "Give the post a title",
            ),
            ("title=T&date=&body=%3Cb%3Eprecious", "Pick a date"),
            (
                "title=T&slug=A/b&date=2027-01-01&body=%3Cb%3Eprecious",
                "The address",
            ),
            (
                "title=T&slug=tags&date=2027-01-01&body=%3Cb%3Eprecious",
                "The address",
            ),
        ] {
            let (status, _, body) = site.post("/admin/new", &cookie, form).await;
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{form}");
            assert!(body.contains(problem), "{problem}");
            assert!(body.contains("\n&lt;b&gt;precious</textarea>"), "{form}");
        }
        // Addresses that lead out of the posts folder.
        for path in ["/admin/edit/..%2Fx", "/admin/edit/%2Fetc%2Fx"] {
            let form = "title=T&date=2027-01-01&body=x&opened=";
            let (status, _, _) = site.post(path, &cookie, form).await;
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{path}");
        }
        assert!(site.state.blog.all().unwrap().is_empty());
    }

    #[tokio::test]
    async fn images_are_checked_saved_and_served() {
        let site = Site::new(login());
        let cookie = site.cookie_from(now());
        let (status, address) = site.upload(&cookie, "../My Photo.svg", PNG).await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(address, "/blog/images/my-photo.png");
        let (status, headers, _) = site.get(&address, "").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers["content-type"], "image/png");

        let svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>";
        let (status, _) = site.upload(&cookie, "a.png", svg).await;
        assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);

        let mut large = PNG.to_vec();
        large.resize(MAX_IMAGE_BYTES, 0);
        let (status, _) = site.upload(&cookie, "large.png", &large).await;
        assert_eq!(status, StatusCode::CREATED);
        for extra in [1, 100 * 1024] {
            large.resize(MAX_IMAGE_BYTES + extra, 0);
            let (status, text) = site.upload(&cookie, "large.png", &large).await;
            assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
            assert_eq!(text, "Images can be up to 2 MB.");
        }
    }

    #[test]
    fn image_types_go_by_contents() {
        assert_eq!(image_type(PNG), Some("png"));
        assert_eq!(image_type(b"\xff\xd8\xff\xe0...."), Some("jpg"));
        assert_eq!(image_type(b"GIF89a...."), Some("gif"));
        assert_eq!(image_type(b"RIFF\x01\x02\x03\x04WEBPVP8 "), Some("webp"));
        for other in [&b""[..], b"GIF88a", b"RIFF1234WAVE", b"<svg>", b"%PDF-1.7"] {
            assert_eq!(image_type(other), None);
        }
    }
}
