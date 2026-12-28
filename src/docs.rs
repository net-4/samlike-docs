use pulldown_cmark::{html, Options, Parser};
use std::collections::HashMap;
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
    /// Raw Markdown (front matter stripped), kept for search.
    pub source: String,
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
                let haystack = format!("{} {}", doc.title, doc.source).to_lowercase();
                if !haystack.contains(&q) {
                    return None;
                }
                // Snippet from the raw source, around the first match if
                // the match is in the body (not just the title).
                let snippet = match doc.source.to_lowercase().find(&q) {
                    Some(p) => snippet_around(&doc.source, p),
                    None => doc.source.lines().next().unwrap_or("").trim().to_string(),
                };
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

fn parse_doc(path: &Path, text: &str) -> Doc {
    let (mut title, mut section, mut order) = (String::new(), "Docs".to_string(), 0u32);
    let mut body = text;

    if let Some(rest) = text.strip_prefix("---\n") {
        if let Some(end) = rest.find("\n---") {
            for line in rest[..end].lines() {
                if let Some((key, value)) = line.split_once(':') {
                    match key.trim() {
                        "title" => title = value.trim().to_string(),
                        "section" => section = value.trim().to_string(),
                        "order" => order = value.trim().parse().unwrap_or(0),
                        _ => {}
                    }
                }
            }
            body = &rest[end + 4..];
        }
    }

    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("doc")
        .to_string();
    let slug = slugify(&stem);
    if title.is_empty() {
        title = stem.replace('-', " ");
    }

    let html = render_markdown(body);

    Doc {
        slug,
        title,
        section,
        order,
        html,
        source: body.trim().to_string(),
    }
}

/// Render Markdown (tables, strikethrough, footnotes) to HTML, with
/// code-block syntax highlighting and Mermaid fences converted to divs.
pub fn render_markdown(body: &str) -> String {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_FOOTNOTES;
    let parser = Parser::new_ext(body, options);
    let mut html = String::new();
    html::push_html(&mut html, parser);
    crate::highlight::highlight_html(&html)
}

/// "01-introduction" -> "introduction"
fn slugify(stem: &str) -> String {
    let stripped = stem.trim_start_matches(|c: char| c.is_ascii_digit());
    stripped.trim_start_matches('-').to_string()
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
