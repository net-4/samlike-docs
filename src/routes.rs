use crate::admin::Login;
use crate::blog::{post_list, Blog};
use crate::docs::{resolve_dir, Docs};
use crate::layout::{escape_html, render};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse};
use axum::{routing::get, Router};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tower_http::services::ServeDir;

pub struct ServerState {
    pub docs: Docs,
    pub repo_root: PathBuf,
    pub blog: Arc<Blog>,
    /// `None` turns the blog editor off.
    pub login: Option<Login>,
}

pub type AppState = Arc<ServerState>;

pub fn router(state: AppState) -> Router {
    let static_dir =
        resolve_dir("STATIC_DIR", "static").unwrap_or_else(|_| std::path::PathBuf::from("static"));

    Router::new()
        .route("/", get(home))
        .route("/book", get(book_page))
        .route("/docs/{slug}", get(doc_page))
        .route("/search", get(search))
        .route("/files", get(crate::files::files_root))
        .route(
            "/files/refresh",
            axum::routing::post(crate::files::files_refresh),
        )
        .route("/files/{*path}", get(crate::files::files_path))
        .route("/blog", get(crate::blog::index))
        .route("/blog/{slug}", get(crate::blog::post))
        .route("/blog/tags/{tag}", get(crate::blog::tag))
        .nest_service("/blog/images", ServeDir::new(state.blog.images_dir()))
        .merge(crate::admin::router(state.clone()))
        .route("/healthz", get(|| async { "ok" }))
        .nest_service("/static", ServeDir::new(static_dir))
        .with_state(state)
}

async fn home(State(state): State<AppState>) -> Html<String> {
    let example = r#"; author: shrehanrajsingh
; date: Thu 31 Dec 11:11PM

.text:
  ; a simple program to calculate fib (n) with fib (0) = 0
  mov r0, 0; variable 1
  mov r1, 1; variable 2
  mov r2, 10; n

l1:
  cmp r2, 0; while (r2 != 0)
  jz l1_end
  sub r2, 1; r2 = r2 - 1
  mov r3, r0; r3 = r0
  mov r0, r1; r0 = r1
  add r1, r3; r1 = r1 + r3
  jmp l1

l1_end:
  exit"#;
    let example = crate::highlight::highlight(example, "asm");

    let posts = state.blog.published().unwrap_or_default();
    let latest = if posts.is_empty() {
        String::new()
    } else {
        format!(
            "<h2>Latest posts</h2>\n{}\n<p><a href=\"/blog\">All posts</a></p>\n\n",
            post_list(&posts[..posts.len().min(3)], "h3")
        )
    };

    let content = format!(
        r#"<div class="hero">
  <h1>samlike</h1>
  <p class="tagline">A simple emulator with an assembler, a small custom CPU, a
  <code>samcode</code> assembly language, and a C backend. Built as a lightweight
  scripting engine for <code>net4::browser</code> instead of a JavaScript interpreter.</p>
  <p>
    <a class="button" href="/docs/quickstart">Get started</a>
    <a class="button ghost" href="/docs/architecture">Architecture</a>
  </p>
</div>

<h2>How it works</h2>
<div class="mermaid">flowchart TD
    A["code.asm<br/>samcode source"] --> B["state.c<br/>parse + codegen"]
    B --> C["CPU memory<br/>32 KiB flat"]
    C --> D["sam_cpu_emulate<br/>fetch / decode / execute"]</div>

<div class="cards">
  <a class="card" href="/docs/quickstart"><h3>Quickstart</h3><p>Build with CMake, run the test program, write your first <code>.asm</code> file.</p></a>
  <a class="card" href="/docs/opcodes"><h3>Opcode reference</h3><p>All 29 opcodes: values, byte lengths, encodings, and assembler forms.</p></a>
  <a class="card" href="/docs/samcode"><h3>samcode syntax</h3><p>Labels, arithmetic, loops and branches, the stack, and addressing modes.</p></a>
  <a class="card" href="/files"><h3>Browse files</h3><p>GitHub-style browser for the <code>samlike</code> source tree, directories, last commits, and highlighted files.</p></a>
  <a class="card" href="/book"><h3>Download the website</h3><p>Open a print-ready book of the documentation and save it as a PDF.</p></a>
</div>

{latest}<h2>Example</h2>
<p>The bundled test program, <code>tests/code.asm</code>, computes <code>fib(10)</code> and leaves <code>55</code> in <code>r0</code>:</p>
<pre><code class="language-asm">{example}</code></pre>"#,
        example = example
    );
    Html(render(&state.docs, "Home", None, &content))
}

async fn book_page(State(state): State<AppState>) -> Html<String> {
    Html(crate::book::render(&state.docs))
}

async fn doc_page(State(state): State<AppState>, Path(slug): Path<String>) -> impl IntoResponse {
    match state.docs.find(&slug) {
        Some(doc) => (
            StatusCode::OK,
            Html(render(&state.docs, &doc.title, Some(&doc.slug), &doc.html)),
        ),
        None => (
            StatusCode::NOT_FOUND,
            Html(render(
                &state.docs,
                "Not found",
                None,
                "<h1>404: page not found</h1><p>There is no documentation page with that slug. Use the sidebar or search to find what you need.</p>",
            )),
        ),
    }
}

async fn search(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> Html<String> {
    let q = params.get("q").cloned().unwrap_or_default();
    let mut content = format!("<h1>Search</h1>");
    if q.trim().is_empty() {
        content.push_str(
            "<p>Enter a query in the search box to search all documentation pages and blog posts.</p>",
        );
        return Html(render(&state.docs, "Search", None, &content));
    }

    let hits = state.docs.search(&q);
    let posts = state.blog.search(&q);
    content.push_str(&format!(
        "<p>{} result(s) for <strong>{}</strong></p>",
        hits.len() + posts.len(),
        escape_html(&q)
    ));
    if hits.is_empty() && posts.is_empty() {
        content.push_str("<p>No matches. Try a register name, opcode, or function like <code>sam_cpu_emulate</code>.</p>");
    }
    for hit in hits {
        content.push_str(&format!(
            "<div class=\"result\"><h3><a href=\"/docs/{}\">{}</a></h3><p class=\"muted\">{}</p><p>{}</p></div>",
            hit.doc.slug,
            escape_html(&hit.doc.title),
            escape_html(&hit.doc.section),
            escape_html(&hit.snippet)
        ));
    }
    for (post, snippet) in posts {
        content.push_str(&format!(
            "<div class=\"result\"><h3><a href=\"/blog/{}\">{}</a></h3><p class=\"muted\">Blog</p><p>{}</p></div>",
            post.slug,
            escape_html(&post.title),
            escape_html(&snippet)
        ));
    }
    Html(render(&state.docs, "Search", None, &content))
}
