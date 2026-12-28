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

## Download the website

Open `/book` from the site navigation to create a print-ready handbook of all
documentation pages. It includes a cover, linked contents, chapter pages with
syntax-colored code, an appendix describing every function in the tracked C
files, and an alphabetical index linking to chapters, sections, and functions.
The browser print dialog opens automatically; choose **Save as PDF** to
download a PDF.

## Deploy on Render (free)

The included `render.yaml` and `Dockerfile` configure a free Render web
service. Push this repository to GitHub, select **New > Blueprint** in Render,
and connect the repository. Render builds the Rust binary, bundles the Markdown
and CSS, and clones the public `samlike` repository into the image for the
source browser.

Render's free web services sleep after 15 minutes without traffic and may take
about a minute to wake. Their filesystem is ephemeral, so a manual repository
refresh is not retained across sleep, restart, or redeploy. New `samlike`
changes are reliably picked up when the service image is rebuilt.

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
- `src/book.rs`, print-ready documentation book with contents and index
- `src/layout.rs`, page shell (header, sidebar, dark-mode toggle, prev/next)
- `src/routes.rs`, `/`, `/book`, `/docs/{slug}`, `/search`, `/healthz`, `/static/*`
- `static/style.css`, site styles and CSS-only dark mode (OS preference plus a
  manual toggle persisted in `localStorage`)
- `static/book.css`, print-book styles
