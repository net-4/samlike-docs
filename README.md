# samlike docs website

Documentation site for [samlike](../samlike): a simple emulator with an
assembler. Rust backend (Axum + Tokio), server-rendered HTML, Markdown docs, a
blog with an editor in the browser, no JavaScript framework and no database.

## Run

```sh
cargo run
```

Then open http://127.0.0.1:8080.

Environment variables: `PORT` (default `8080`), `HOST` (default
`127.0.0.1`), `DOCS_DIR`, `STATIC_DIR`, and the [blog's](#blog).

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

## Blog

Posts are written at `/admin`: log in, write in Markdown, preview, save a draft
or publish. Published posts appear at `/blog`, on their tags' pages, in the site
search, and the newest three on the home page. The printable handbook leaves
them out.

Render wipes the server's disk whenever the service sleeps or restarts, so posts
live in a private GitHub repository of their own,
[net-4/samlike-blog](https://github.com/net-4/samlike-blog). The server clones it
on start and pushes a commit for every change. If GitHub can't be reached, the
docs still work and the blog comes back by itself.

| Variable | Meaning |
|---|---|
| `ADMIN_PASSWORD` | Password for `/admin`, at least 12 characters. Without it, `/admin` is off. |
| `BLOG_REPO` | Address of the posts repository, set in the `Dockerfile`. Without it, posts are saved in a local folder and git is not used. |
| `BLOG_GITHUB_TOKEN` | GitHub token that can read and write that repository. |
| `BLOG_AUTHOR` | Author of the commits, as `Name <email>`, set in the `Dockerfile`. |
| `BLOG_DIR` | Folder for the posts, `blog` by default. |

To write posts on your own computer, without GitHub:

```sh
ADMIN_PASSWORD='at least 12 characters' cargo run
```

To set the blog up on Render:

1. Create the repository with at least one file in it. Keep it private, or
   anyone can read your drafts there.
2. Create a [fine-grained token](https://github.com/settings/personal-access-tokens/new?name=samlike-blog&description=Lets+the+docs+site+save+blog+posts&target_name=net-4&expires_in=none&contents=write).
   The link fills in everything but the repository: under **Repository access**,
   choose **Only select repositories** and pick the posts repository.
3. In Render, open the service's **Environment** page and add
   `BLOG_GITHUB_TOKEN` and `ADMIN_PASSWORD`. Render only asks for the secrets in
   `render.yaml` when it first creates a service.

When the token expires, published posts disappear from the site until it is
replaced. The posts themselves are safe on GitHub.

Good to know:

- Images added in the editor are public straight away, even if the post is a
  draft. Photos are made smaller in the browser, which also removes the location
  that phones store in them. To delete an image, delete it on GitHub.
- Posts can be edited on GitHub too. Opening `/admin` fetches the changes.
- Changing the password or the token logs everyone out.
- The server accepts ten login attempts a minute, from everyone together.

Each post is a file, `posts/<address>.md`:

```markdown
---
title: Why samlike exists
date: 2027-01-01
tags: samlike, browser
summary: One or two sentences for the list of posts.
draft: true
---
```

## Layout

- `src/main.rs`, bootstrap
- `src/docs.rs`, load, front matter, Markdown rendering, search
- `src/book.rs`, print-ready documentation book with contents and index
- `src/blog.rs`, posts: files, storage, search, and the pages under `/blog`
- `src/admin.rs`, the blog editor under `/admin`, and its login
- `src/files.rs`, browser for the `samlike` source code under `/files`
- `src/git.rs`, running git for the file browser and the blog
- `src/layout.rs`, page shell (header, sidebar, dark-mode toggle, prev/next)
- `src/routes.rs`, `/`, `/book`, `/docs/{slug}`, `/search`, `/healthz`, `/static/*`
- `static/style.css`, site styles and CSS-only dark mode (OS preference plus a
  manual toggle persisted in `localStorage`)
- `static/book.css`, print-book styles
- `static/editor.js`, extras for the blog editor: keeps unsaved text, adds images
