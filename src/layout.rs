use crate::docs::{Docs, TocItem};

const SECTION_TIMELINE_SCRIPT: &str = r#"<script>
(function () {
  var timeline = document.querySelector(".section-timeline");
  if (!timeline) return;
  var links = Array.from(timeline.querySelectorAll("a[href^='#']"));
  function linkId(link) {
    var id = link.hash.slice(1);
    try { return decodeURIComponent(id); }
    catch (_) { return id; }
  }
  function activate(id) {
    links.forEach(function (link) {
      var active = linkId(link) === id;
      link.classList.toggle("active", active);
      link.closest("li").classList.toggle("active", active);
      if (active) link.setAttribute("aria-current", "location");
      else link.removeAttribute("aria-current");
    });
  }

  var sections = links.map(function (link) {
    return document.getElementById(linkId(link));
  }).filter(Boolean);
  if (!sections.length) return;

  var pendingId = null;
  var settleTimer = 0;
  var scheduled = false;
  function updateFromScroll() {
    var active = sections[0];
    var marker = 100;
    for (var i = 0; i < sections.length; i++) {
      if (sections[i].getBoundingClientRect().top <= marker) active = sections[i];
      else break;
    }
    if (window.innerHeight + window.scrollY >= document.documentElement.scrollHeight - 2) {
      active = sections[sections.length - 1];
    }
    activate(active.id);
  }

  function settlePending() {
    pendingId = null;
    updateFromScroll();
  }
  function onScroll() {
    if (scheduled) return;
    scheduled = true;
    requestAnimationFrame(function () {
      scheduled = false;
      if (pendingId) {
        activate(pendingId);
        window.clearTimeout(settleTimer);
        settleTimer = window.setTimeout(settlePending, 220);
      } else {
        updateFromScroll();
      }
    });
  }

  if (location.hash) {
    var initialId = location.hash.slice(1);
    try { initialId = decodeURIComponent(initialId); }
    catch (_) {}
    if (sections.some(function (section) { return section.id === initialId; })) {
      activate(initialId);
    } else {
      updateFromScroll();
    }
  } else {
    updateFromScroll();
  }

  window.addEventListener("scroll", onScroll, { passive: true });
  window.addEventListener("resize", onScroll);
  links.forEach(function (link) {
    link.addEventListener("click", function () {
      pendingId = linkId(link);
      activate(pendingId);
      window.clearTimeout(settleTimer);
      settleTimer = window.setTimeout(settlePending, 220);
    });
  });
})();
</script>"#;

pub fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// What a page puts into the shared shell.
#[derive(Default)]
pub struct Page<'a> {
    pub title: &'a str,
    /// Description for search engines, if the page has its own.
    pub description: Option<&'a str>,
    /// Slug of the doc to mark as current in the sidebar.
    pub current_doc: Option<&'a str>,
    /// Entries for "On this page".
    pub toc: &'a [TocItem],
    /// Address and title of the page before this one, and of the one after.
    pub prev: Option<(String, &'a str)>,
    pub next: Option<(String, &'a str)>,
    /// The page itself, already HTML.
    pub content: &'a str,
}

/// Render a full page: header, sidebar nav, `content` (already HTML), and
/// prev/next links when `current_slug` matches a doc.
pub fn render(docs: &Docs, title: &str, current_slug: Option<&str>, content: &str) -> String {
    let index = current_slug.and_then(|slug| docs.index_of(slug));
    let link = |i: usize| {
        let doc = docs.docs.get(i)?;
        Some((format!("/docs/{}", doc.slug), doc.title.as_str()))
    };
    render_page(
        docs,
        &Page {
            title,
            current_doc: current_slug,
            toc: index.map_or(&[], |i| &docs.docs[i].toc),
            prev: index.and_then(|i| i.checked_sub(1)).and_then(link),
            next: index.and_then(|i| link(i + 1)),
            content,
            ..Page::default()
        },
    )
}

/// Render a full page: header, docs sidebar, and everything in `page`.
pub fn render_page(docs: &Docs, page: &Page) -> String {
    let content = page.content;
    let mut nav = String::new();
    for (section, items) in docs.nav_sections() {
        nav.push_str(&format!(
            "<h3 class=\"nav-section\">{}</h3><ul class=\"nav-list\">",
            escape_html(section)
        ));
        for doc in items {
            let active = page.current_doc == Some(doc.slug.as_str());
            nav.push_str(&format!(
                "<li><a href=\"/docs/{}\"{}>{}</a></li>",
                doc.slug,
                if active {
                    " class=\"active\" aria-current=\"page\""
                } else {
                    ""
                },
                escape_html(&doc.title)
            ));
        }
        nav.push_str("</ul>");
    }

    let (layout_class, timeline, timeline_script) = if page.toc.is_empty() {
        ("layout", String::new(), "")
    } else {
        (
            "layout has-timeline",
            render_timeline(page.toc),
            SECTION_TIMELINE_SCRIPT,
        )
    };

    // Load Mermaid (CDN) only on pages that actually contain a diagram,
    // so plain doc pages stay JS-free apart from the theme toggle.
    let mermaid_scripts = if content.contains("class=\"mermaid\"") {
        r#"<div class="modal" id="chart-modal" role="dialog" aria-modal="true" aria-label="Enlarged chart">
  <div class="modal-backdrop" data-close></div>
  <div class="modal-content">
    <button class="modal-close" type="button" data-close aria-label="Close enlarged chart">&times;</button>
    <div class="modal-chart" id="modal-chart"></div>
  </div>
</div>
<script src="https://cdn.jsdelivr.net/npm/mermaid@11.17.2/dist/mermaid.min.js"></script>
<script>
  (function () {
    var set = document.documentElement.dataset.theme;
    var dark = set ? set === "dark" : window.matchMedia("(prefers-color-scheme: dark)").matches;
    mermaid.initialize({ startOnLoad: true, securityLevel: "strict", theme: dark ? "dark" : "default" });

    // Click a diagram to pop it up enlarged in a modal. The SVG is moved
    // (not cloned) so its generated ids stay unique; closing moves it back.
    var modal = document.getElementById("chart-modal");
    var chart = document.getElementById("modal-chart");
    var saved = null;
    function close() {
      if (!saved) return;
      saved.parent.insertBefore(saved.svg, saved.next);
      saved = null;
      modal.classList.remove("open");
      document.body.classList.remove("modal-open");
    }
    document.querySelectorAll(".mermaid").forEach(function (el) {
      el.addEventListener("click", function () {
        var svg = el.querySelector("svg");
        if (!svg || saved) return;
        saved = { svg: svg, parent: el, next: svg.nextSibling };
        chart.appendChild(svg);
        modal.classList.add("open");
        document.body.classList.add("modal-open");
      });
    });
    modal.querySelectorAll("[data-close]").forEach(function (el) {
      el.addEventListener("click", close);
    });
    document.addEventListener("keydown", function (e) {
      if (e.key === "Escape") close();
    });
  })();
</script>"#
    } else {
        ""
    };

    let mut pager = String::new();
    if let Some((href, title)) = &page.prev {
        pager.push_str(&format!(
            "<a class=\"pager\" href=\"{href}\"><span>← Previous</span>{}</a>",
            escape_html(title)
        ));
    }
    if let Some((href, title)) = &page.next {
        pager.push_str(&format!(
            "<a class=\"pager next\" href=\"{href}\"><span>Next →</span>{}</a>",
            escape_html(title)
        ));
    }

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title} | samlike</title>
<meta name="description" content="{description}">
<link rel="icon" type="image/png" sizes="64x64" href="/static/favicon.png?v=2">
<link rel="stylesheet" href="/static/style.css?v=2">
<script>
  // Set the theme before first paint; falls back to the OS preference.
  (function () {{
    var saved = localStorage.getItem("samlike-theme");
    if (saved) document.documentElement.dataset.theme = saved;
  }})();
</script>
</head>
<body>
<header class="topbar">
  <input type="checkbox" id="menu-toggle" class="menu-toggle">
  <a class="brand" href="/">samlike</a>
  <label for="menu-toggle" class="menu-toggle-label" aria-label="Toggle navigation menu">☰ Menu</label>
  <nav class="topnav" aria-label="Primary">
    <a href="/docs/introduction">Docs</a>
    <a href="/blog">Blog</a>
    <a href="/files">Files</a>
    <a href="/book">Download the website</a>
    <a href="https://github.com/net-4/samlike" rel="noopener">GitHub</a>
  </nav>
  <button id="theme-toggle" type="button" aria-label="Toggle dark mode">Dark</button>
</header>
<div class="{layout_class}">
  <aside class="sidebar">
    <input type="checkbox" id="nav-toggle" class="nav-toggle">
    <label for="nav-toggle" class="nav-toggle-label">Browse documentation</label>
    <form class="search" action="/search" method="get" role="search">
      <input type="search" name="q" placeholder="Search docs…" aria-label="Search docs" autocomplete="off">
    </form>
    <nav aria-label="Documentation">{nav}</nav>
  </aside>
  <main class="content">
    {content}
    {pager}
  </main>
  {timeline}
</div>
<footer class="footer">
  <p>samlike: a simple emulator with an assembler. Documentation served by a Rust (Axum) backend.</p>
  <p><a href="https://github.com/net-4/samlike" rel="noopener">github.com/net-4/samlike</a></p>
</footer>
<script>
  (function () {{
    var btn = document.getElementById("theme-toggle");
    function effective() {{
      var set = document.documentElement.dataset.theme;
      if (set) return set;
      return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
    }}
    function label() {{ btn.textContent = effective() === "dark" ? "Light" : "Dark"; }}
    label();
    btn.addEventListener("click", function () {{
      var next = effective() === "dark" ? "light" : "dark";
      document.documentElement.dataset.theme = next;
      localStorage.setItem("samlike-theme", next);
      label();
    }});
  }})();
</script>
{timeline_script}
{mermaid_scripts}
</body>
</html>"#,
        title = escape_html(page.title),
        description = escape_html(
            page.description
                .unwrap_or("samlike: a simple emulator with an assembler.")
        ),
        nav = nav,
        layout_class = layout_class,
        content = content,
        pager = pager,
        timeline = timeline,
        timeline_script = timeline_script,
        mermaid_scripts = mermaid_scripts,
    )
}

fn render_timeline(items: &[TocItem]) -> String {
    let mut html = String::from(
        r#"<aside class="section-timeline" aria-label="On this page">
  <p class="section-timeline-title">On this page</p>
  <nav aria-label="Section timeline"><ol>"#,
    );
    for item in items {
        let class = if item.level == 3 {
            " class=\"timeline-subsection\""
        } else {
            ""
        };
        html.push_str(&format!(
            "<li{class}><a href=\"#{id}\">{title}</a></li>",
            id = escape_html(&item.id),
            title = escape_html(&item.title),
        ));
    }
    html.push_str("</ol></nav></aside>");
    html
}
