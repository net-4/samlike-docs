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
    pub docs: Arc<Docs>,
    pub repo_root: PathBuf,
}

pub type AppState = Arc<ServerState>;

pub fn router(docs: Arc<Docs>, repo_root: PathBuf) -> Router {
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
        .route("/healthz", get(|| async { "ok" }))
        .nest_service("/static", ServeDir::new(static_dir))
        .with_state(Arc::new(ServerState { docs, repo_root }))
}

async fn home(State(state): State<AppState>) -> Html<String> {
    let example = r#".data:
  var: db 10, 20
  var2: db "Hello, World!", 0

.text:
  mov r0, 5
  mov r1, r0
  mov r2, [var]
  mov r3, [var + 2]
  mov r4, [%r0]
  mov r5, [%r0 + 1 * 8]

  lea r6, [%r0]
  lea r7, [%r0 - 2]
  lea r8, [%r0 + 5]
  lea r9, [%r0 + 2 * 8]

  exit"#;
    let example = crate::highlight::highlight(example, "asm");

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
  <a class="card" href="/docs/opcodes"><h3>Opcode reference</h3><p>All 21 opcodes: values, byte lengths, and what the assembler can emit.</p></a>
  <a class="card" href="/docs/samcode"><h3>samcode syntax</h3><p>Sections, labels, <code>db</code>, <code>mov</code> and <code>lea</code> addressing modes.</p></a>
  <a class="card" href="/files"><h3>Browse files</h3><p>GitHub-style browser for the <code>samlike</code> source tree, directories, last commits, and highlighted files.</p></a>
  <a class="card" href="/book"><h3>Download the website</h3><p>Open a print-ready book of the documentation and save it as a PDF.</p></a>
</div>

<h2>Example</h2>
<p>The canonical test program, <code>tests/code.asm</code>:</p>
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
        content
            .push_str("<p>Enter a query in the search box to search all documentation pages.</p>");
        return Html(render(&state.docs, "Search", None, &content));
    }

    let hits = state.docs.search(&q);
    content.push_str(&format!(
        "<p>{} result(s) for <strong>{}</strong></p>",
        hits.len(),
        escape_html(&q)
    ));
    if hits.is_empty() {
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
    Html(render(&state.docs, "Search", None, &content))
}
