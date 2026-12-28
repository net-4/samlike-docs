# samlike docs website

Documentation site for [samlike](../samlike): a simple emulator with an
assembler. Rust backend (Axum + Tokio), server-rendered HTML, Markdown docs,
no JavaScript framework and no database.

## Run

```sh
cargo run
```

Then open http://127.0.0.1:8080.

Environment variables: `PORT` (default `8080`), `HOST` (default
`127.0.0.1`), `DOCS_DIR`, `STATIC_DIR`.

Docs are Markdown files in `docs/`, loaded and rendered once at startup.
Edit a file and restart to see changes. Diagrams are written as
`` ```mermaid `` fences and rendered client-side by Mermaid (CDN), loaded
only on pages that contain one. Each file starts with front matter:

```markdown
---
title: Quickstart
section: Getting Started
order: 2
---
```

## Layout

- `src/main.rs`, bootstrap
- `src/docs.rs`, load, front matter, Markdown rendering, search
- `src/layout.rs`, page shell (header, sidebar, dark-mode toggle, prev/next)
- `src/routes.rs`, `/`, `/docs/{slug}`, `/search`, `/healthz`, `/static/*`
- `static/style.css`, the only stylesheet (CSS-only dark mode via
  `prefers-color-scheme`, plus a manual toggle persisted in `localStorage`)
