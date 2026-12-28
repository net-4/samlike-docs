use crate::docs::Docs;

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

/// Render a full page: header, sidebar nav, `content` (already HTML), and
/// prev/next links when `current_slug` matches a doc.
pub fn render(docs: &Docs, title: &str, current_slug: Option<&str>, content: &str) -> String {
    let mut nav = String::new();
    for (section, items) in docs.nav_sections() {
        nav.push_str(&format!(
            "<h3 class=\"nav-section\">{}</h3><ul class=\"nav-list\">",
            escape_html(section)
        ));
        for doc in items {
            let active = current_slug == Some(doc.slug.as_str());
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
    if let Some(slug) = current_slug {
        if let Some(idx) = docs.index_of(slug) {
            if idx > 0 {
                let prev = &docs.docs[idx - 1];
                pager.push_str(&format!(
                    "<a class=\"pager\" href=\"/docs/{}\"><span>← Previous</span>{}</a>",
                    prev.slug,
                    escape_html(&prev.title)
                ));
            }
            if let Some(next) = docs.docs.get(idx + 1) {
                pager.push_str(&format!(
                    "<a class=\"pager next\" href=\"/docs/{}\"><span>Next →</span>{}</a>",
                    next.slug,
                    escape_html(&next.title)
                ));
            }
        }
    }

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title} | samlike</title>
<meta name="description" content="samlike: a simple emulator with an assembler.">
<link rel="icon" type="image/png" sizes="64x64" href="/static/favicon.png?v=2">
<link rel="stylesheet" href="/static/style.css">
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
    <a href="/files">Files</a>
    <a href="https://github.com/net-4/samlike" rel="noopener">GitHub</a>
  </nav>
  <button id="theme-toggle" type="button" aria-label="Toggle dark mode">Dark</button>
</header>
<div class="layout">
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
{mermaid_scripts}
</body>
</html>"#,
        title = escape_html(title),
        nav = nav,
        content = content,
        pager = pager,
        mermaid_scripts = mermaid_scripts,
    )
}
