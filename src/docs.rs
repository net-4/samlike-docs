use pulldown_cmark::{html, Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Doc {
    pub slug: String,
    pub title: String,
    pub section: String,
    pub order: u32,
    pub html: String,
    pub toc: Vec<TocItem>,
    /// Raw Markdown (front matter stripped), kept for search.
    pub source: String,
}

#[derive(Debug, Clone)]
pub struct TocItem {
    pub id: String,
    pub title: String,
    pub level: u8,
}

#[derive(Debug)]
pub struct SearchHit<'a> {
    pub doc: &'a Doc,
    pub snippet: String,
}

#[derive(Debug)]
pub struct Docs {
    pub docs: Vec<Doc>,
    by_slug: HashMap<String, usize>,
}

impl Docs {
    pub fn load() -> Result<Self, Box<dyn Error>> {
        let dir = resolve_dir("DOCS_DIR", "docs")?;
        let mut entries: Vec<PathBuf> = fs::read_dir(&dir)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|ext| ext == "md"))
            .collect();
        entries.sort();

        let mut docs: Vec<Doc> = Vec::new();
        for path in entries {
            let text = fs::read_to_string(&path)?;
            docs.push(parse_doc(&path, &text));
        }
        docs.sort_by_key(|d| (d.order, d.slug.clone()));

        let mut by_slug = HashMap::new();
        for (i, d) in docs.iter().enumerate() {
            by_slug.insert(d.slug.clone(), i);
        }
        Ok(Self { docs, by_slug })
    }

    pub fn find(&self, slug: &str) -> Option<&Doc> {
        self.by_slug.get(slug).map(|&i| &self.docs[i])
    }

    pub fn index_of(&self, slug: &str) -> Option<usize> {
        self.by_slug.get(slug).copied()
    }

    /// Sections in first-appearance order, docs already sorted by `order`.
    pub fn nav_sections(&self) -> Vec<(&str, Vec<&Doc>)> {
        let mut sections: Vec<(&str, Vec<&Doc>)> = Vec::new();
        for doc in &self.docs {
            if let Some(entry) = sections.iter_mut().find(|(name, _)| *name == doc.section) {
                entry.1.push(doc);
            } else {
                sections.push((doc.section.as_str(), vec![doc]));
            }
        }
        sections
    }

    pub fn search(&self, query: &str) -> Vec<SearchHit<'_>> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        self.docs
            .iter()
            .filter_map(|doc| {
                let snippet = matching_snippet(&q, &doc.title, &doc.source)?;
                Some(SearchHit { doc, snippet })
            })
            .collect()
    }
}

/// Resolve a content directory: env var, `./<name>`, then relative to the
/// executable (`<exe>/../..` covers `target/debug/<bin>` → project root).
pub fn resolve_dir(env_name: &str, name: &str) -> Result<PathBuf, Box<dyn Error>> {
    if let Ok(dir) = std::env::var(env_name) {
        if !dir.is_empty() {
            return Ok(PathBuf::from(dir));
        }
    }
    let mut candidates = vec![PathBuf::from(name)];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(name));
            candidates.push(dir.join("../..").join(name));
        }
    }
    for candidate in candidates {
        if candidate.is_dir() {
            return Ok(candidate);
        }
    }
    Err(format!("could not find `{name}/` directory").into())
}

/// Split off the `---` block of `key: value` lines at the top of a Markdown
/// file. Returns the values by key, and the text after the block.
pub fn front_matter(text: &str) -> (HashMap<&str, &str>, &str) {
    let Some(rest) = text.strip_prefix("---\n") else {
        return (HashMap::new(), text);
    };
    let Some(end) = rest.find("\n---") else {
        return (HashMap::new(), text);
    };
    let fields = rest[..end]
        .lines()
        .filter_map(|line| line.split_once(':'))
        .map(|(key, value)| (key.trim(), value.trim()))
        .collect();
    (fields, &rest[end + 4..])
}

fn parse_doc(path: &Path, text: &str) -> Doc {
    let (fields, body) = front_matter(text);
    let mut title = fields.get("title").unwrap_or(&"").to_string();
    let section = fields.get("section").unwrap_or(&"Docs").to_string();
    let order = fields
        .get("order")
        .and_then(|order| order.parse().ok())
        .unwrap_or(0);

    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("doc")
        .to_string();
    let slug = slugify(&stem);
    if title.is_empty() {
        title = stem.replace('-', " ");
    }

    let (html, toc) = render_markdown_with_toc(body);

    Doc {
        slug,
        title,
        section,
        order,
        html,
        toc,
        source: body.trim().to_string(),
    }
}

/// Render Markdown (tables, strikethrough, footnotes) to HTML, with
/// code-block syntax highlighting and Mermaid fences converted to divs.
pub fn render_markdown(body: &str) -> String {
    render_markdown_with_toc(body).0
}

/// Like [`render_markdown`], also returning the entries for "On this page".
pub fn render_markdown_with_toc(body: &str) -> (String, Vec<TocItem>) {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_FOOTNOTES;
    let events: Vec<Event<'_>> = Parser::new_ext(body, options).collect();
    let mut rendered_events = Vec::with_capacity(events.len());
    let mut toc = Vec::new();
    let mut used_ids = HashSet::new();
    let mut i = 0;

    while i < events.len() {
        let heading = match &events[i] {
            Event::Start(Tag::Heading {
                level,
                id,
                classes,
                attrs,
            }) if matches!(*level, HeadingLevel::H2 | HeadingLevel::H3) => {
                Some((*level, id.clone(), classes.clone(), attrs.clone()))
            }
            _ => None,
        };

        let Some((level, existing_id, classes, attrs)) = heading else {
            rendered_events.push(events[i].clone());
            i += 1;
            continue;
        };

        let end = (i + 1..events.len())
            .find(|&index| {
                matches!(
                    &events[index],
                    Event::End(TagEnd::Heading(end_level)) if *end_level == level
                )
            })
            .expect("pulldown-cmark emits balanced heading events");
        let title = plain_heading_text(&events[i + 1..end]);
        let id = existing_id
            .map(|value| value.to_string())
            .unwrap_or_else(|| unique_heading_id(&title, &mut used_ids));
        let toc_level = match level {
            HeadingLevel::H2 => 2,
            HeadingLevel::H3 => 3,
            _ => unreachable!("only h2 and h3 headings enter the timeline"),
        };

        if !title.is_empty() {
            toc.push(TocItem {
                id: id.clone(),
                title,
                level: toc_level,
            });
        }

        rendered_events.push(Event::Start(Tag::Heading {
            level,
            id: Some(id.into()),
            classes,
            attrs,
        }));
        rendered_events.extend(events[i + 1..=end].iter().cloned());
        i = end + 1;
    }

    let mut rendered_html = String::new();
    html::push_html(&mut rendered_html, rendered_events.into_iter());
    (crate::highlight::highlight_html(&rendered_html), toc)
}

fn plain_heading_text(events: &[Event<'_>]) -> String {
    let mut text = String::new();
    for event in events {
        match event {
            Event::Text(value) | Event::Code(value) | Event::InlineMath(value) => {
                text.push_str(value);
            }
            Event::SoftBreak | Event::HardBreak => text.push(' '),
            _ => {}
        }
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn unique_heading_id(title: &str, used_ids: &mut HashSet<String>) -> String {
    let mut base = String::new();
    let mut separator = false;
    for ch in title.to_lowercase().chars() {
        if ch.is_alphanumeric() {
            if separator && !base.is_empty() {
                base.push('-');
            }
            base.push(ch);
            separator = false;
        } else {
            separator = true;
        }
    }
    if base.is_empty() {
        base.push_str("section");
    }

    let mut id = base.clone();
    let mut suffix = 2;
    while !used_ids.insert(id.clone()) {
        id = format!("{base}-{suffix}");
        suffix += 1;
    }
    id
}

/// "01-introduction" -> "introduction"
fn slugify(stem: &str) -> String {
    let stripped = stem.trim_start_matches(|c: char| c.is_ascii_digit());
    stripped.trim_start_matches('-').to_string()
}

/// If `query` (in lowercase) is in the title or the text, returns the part of
/// the text around the first match, or its first line if only the title matches.
pub fn matching_snippet(query: &str, title: &str, source: &str) -> Option<String> {
    if let Some(pos) = source.to_lowercase().find(query) {
        return Some(snippet_around(source, pos));
    }
    format!("{title} {source}")
        .to_lowercase()
        .contains(query)
        .then(|| source.lines().next().unwrap_or("").trim().to_string())
}

fn snippet_around(source: &str, pos: usize) -> String {
    let start = pos.saturating_sub(60);
    let end = (pos + 160).min(source.len());
    let start = (0..=start)
        .rev()
        .find(|&i| source.is_char_boundary(i))
        .unwrap_or(0);
    let end = (end..=source.len())
        .find(|&i| source.is_char_boundary(i))
        .unwrap_or(source.len());
    let text = source[start..end].replace('\n', " ");
    format!("…{}…", text.trim())
}

#[cfg(test)]
mod tests {
    use super::render_markdown_with_toc;

    #[test]
    fn headings_get_anchor_ids_and_timeline_entries() {
        let (html, toc) = render_markdown_with_toc(
            "# Example\n\n## What exists today\n\n### `call` and labels\n\n## What exists today\n",
        );

        assert!(html.contains("<h2 id=\"what-exists-today\">What exists today</h2>"));
        assert!(html.contains("<h3 id=\"call-and-labels\"><code>call</code> and labels</h3>"));
        assert!(html.contains("<h2 id=\"what-exists-today-2\">"));
        assert_eq!(toc.len(), 3);
        assert_eq!(toc[1].title, "call and labels");
        assert_eq!(toc[1].level, 3);
    }
}
