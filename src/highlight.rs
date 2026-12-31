//! Tiny server-side syntax highlighter for `asm`, `c` and `sh` code blocks.
//! Deliberately dependency-free: a small scanner that emits
//! `<span class="tok-*">` tokens. Unknown languages pass through escaped.

use crate::layout::escape_html;

fn span(class: &str, text: &str) -> String {
    format!("<span class=\"tok-{class}\">{}</span>", escape_html(text))
}

fn is_asm(word: &str) -> bool {
    matches!(
        word,
        "mov"
            | "lea"
            | "add"
            | "addi"
            | "addi2"
            | "add2"
            | "sub"
            | "sub2"
            | "cmp"
            | "jmp"
            | "jz"
            | "jnz"
            | "call"
            | "ret"
            | "nop"
            | "exit"
            | "jump"
            | "jumpabs"
            | "push"
            | "push2"
            | "pop"
            | "pop2"
            | "pushr"
            | "pushi"
            | "db"
            | "dw"
            | "equ"
            | "porta"
            | "portb"
            | "pcall"
            | "rep"
            | "movsb"
            | "movi"
    )
}

fn is_c_keyword(word: &str) -> bool {
    matches!(
        word,
        "include"
            | "define"
            | "typedef"
            | "struct"
            | "enum"
            | "union"
            | "static"
            | "const"
            | "extern"
            | "if"
            | "else"
            | "while"
            | "for"
            | "return"
            | "break"
            | "continue"
            | "switch"
            | "case"
            | "default"
            | "void"
            | "int"
            | "char"
            | "float"
            | "double"
            | "long"
            | "short"
            | "unsigned"
            | "signed"
            | "sizeof"
            | "volatile"
    ) || word.ends_with("_t")
}

fn is_shell(word: &str) -> bool {
    matches!(
        word,
        "cmake" | "cargo" | "git" | "cd" | "ls" | "echo" | "export" | "rustc"
    )
}

fn is_register(word: &str) -> bool {
    (word.len() >= 2 && word.starts_with('r') && word[1..].chars().all(|c| c.is_ascii_digit()))
        || matches!(word, "rsp" | "rbp" | "rsi" | "rdi" | "rcx")
}

pub fn highlight(code: &str, lang: &str) -> String {
    let lang = lang.to_ascii_lowercase();
    if !matches!(
        lang.as_str(),
        "asm" | "samcode" | "c" | "h" | "sh" | "bash" | "shell"
    ) {
        return escape_html(code);
    }
    let chars: Vec<char> = code.chars().collect();
    let mut out = String::with_capacity(code.len() + 64);
    let mut i = 0;
    let mut line_start = true; // only whitespace seen so far on this line

    while i < chars.len() {
        let c = chars[i];

        if c == '\n' {
            out.push('\n');
            i += 1;
            line_start = true;
            continue;
        }
        if c.is_whitespace() {
            out.push(c);
            i += 1;
            continue;
        }

        // C preprocessor line: #include / #define …
        if lang == "c" && c == '#' && line_start {
            let start = i;
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            let text: String = chars[start..i].iter().collect();
            out.push_str(&span("dir", &text));
            line_start = false;
            continue;
        }

        // Comments (strings are handled first when a quote comes first).
        let comment_len = if lang == "asm" && c == ';' {
            Some(1)
        } else if (lang == "c" || lang == "h") && c == '/' && chars.get(i + 1) == Some(&'/') {
            Some(2)
        } else if (lang == "sh" || lang == "bash" || lang == "shell") && c == '#' {
            Some(1)
        } else {
            None
        };
        if let Some(_n) = comment_len {
            let start = i;
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            let text: String = chars[start..i].iter().collect();
            out.push_str(&span("com", &text));
            line_start = false;
            continue;
        }
        if (lang == "c" || lang == "h") && c == '/' && chars.get(i + 1) == Some(&'*') {
            let start = i;
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(chars.len());
            let text: String = chars[start..i].iter().collect();
            out.push_str(&span("com", &text));
            line_start = false;
            continue;
        }

        // Strings / char literals, honouring backslash escapes.
        if c == '"' || c == '\'' {
            let quote = c;
            let start = i;
            i += 1;
            while i < chars.len() {
                if chars[i] == '\\' {
                    i = (i + 2).min(chars.len());
                    continue;
                }
                if chars[i] == quote {
                    i += 1;
                    break;
                }
                if chars[i] == '\n' {
                    break;
                }
                i += 1;
            }
            let text: String = chars[start..i].iter().collect();
            out.push_str(&span("str", &text));
            line_start = false;
            continue;
        }

        // Directives: .data: .text: .extern … (asm only, so shell
        // file extensions like `.asm` / `.sh` stay plain)
        if (lang == "asm" || lang == "samcode")
            && c == '.'
            && chars.get(i + 1).is_some_and(|n| n.is_ascii_alphabetic())
        {
            let start = i;
            i += 1;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            if chars.get(i) == Some(&':') {
                i += 1;
            }
            let text: String = chars[start..i].iter().collect();
            out.push_str(&span("dir", &text));
            line_start = false;
            continue;
        }

        // Numbers: decimal, hex, dotted.
        if c.is_ascii_digit() {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == '.')
            {
                i += 1;
            }
            let text: String = chars[start..i].iter().collect();
            out.push_str(&span("num", &text));
            line_start = false;
            continue;
        }

        // Identifiers, keywords, registers, labels, function calls.
        if c.is_ascii_alphabetic() || c == '_' || c == '$' {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == '$')
            {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let is_label =
                (lang == "asm" || lang == "samcode") && line_start && chars.get(i) == Some(&':');
            let mut next = i;
            while next < chars.len() && chars[next].is_whitespace() {
                next += 1;
            }
            let is_call = chars.get(next) == Some(&'(');

            if is_label {
                out.push_str(&span("label", &word));
                out.push(':');
                i += 1; // consume ':'
            } else if (lang == "asm" || lang == "samcode") && is_register(&word) {
                out.push_str(&span("reg", &word));
            } else if (lang == "asm" || lang == "samcode") && is_asm(&word) {
                out.push_str(&span("kw", &word));
            } else if (lang == "c" || lang == "h") && is_c_keyword(&word) {
                out.push_str(&span("kw", &word));
            } else if (lang == "sh" || lang == "bash" || lang == "shell") && is_shell(&word) {
                out.push_str(&span("kw", &word));
            } else if (lang == "c" || lang == "h") && is_call {
                out.push_str(&span("fn", &word));
            } else {
                out.push_str(&escape_html(&word));
            }
            line_start = false;
            continue;
        }

        // Everything else: punctuation, paths, operators.
        out.push_str(&escape_html(&c.to_string()));
        line_start = false;
        i += 1;
    }
    out
}

/// Post-process pulldown-cmark HTML: highlight every
/// `<pre><code class="language-X">…</code></pre>` block.
pub fn highlight_html(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find("<pre><code") {
        // Skip past `<pre>` and then past the `<code …>` opening tag.
        let first = match rest[start..].find('>') {
            Some(p) => start + p + 1,
            None => break,
        };
        let open_end = match rest[first..].find('>') {
            Some(p) => first + p + 1,
            None => break,
        };
        let close = match rest[open_end..].find("</code></pre>") {
            Some(p) => open_end + p,
            None => break,
        };
        let open_tag = &rest[start..open_end];
        out.push_str(&rest[..start]);
        let lang = open_tag
            .split("class=\"language-")
            .nth(1)
            .and_then(|s| s.split('"').next())
            .unwrap_or("")
            .to_string();
        if lang.is_empty() {
            out.push_str(&rest[start..close + "</code></pre>".len()]);
        } else if lang == "mermaid" {
            // Mermaid reads the diagram source from a div's text content,
            // so hand it the raw (escaped) code instead of highlighting it.
            let raw = unescape(&rest[open_end..close]);
            out.push_str(&format!(
                "<div class=\"mermaid\">{}</div>",
                escape_html(&raw.trim())
            ));
        } else {
            let raw = unescape(&rest[open_end..close]);
            out.push_str(&format!(
                "<pre><code class=\"language-{lang}\">{}</code></pre>",
                highlight(&raw, &lang)
            ));
        }
        rest = &rest[close + "</code></pre>".len()..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_asm_block() {
        let html = "<pre><code class=\"language-asm\">.data:\n  var: db 10, 20\n\n.text:\n  mov r0, 5 ; comment\n</code></pre>";
        let out = highlight_html(html);
        println!("{out}");
        assert!(out.contains("tok-dir"), "directive missing");
        assert!(out.contains("tok-label"), "label missing");
        assert!(out.contains("tok-kw"), "keyword missing");
        assert!(out.contains("tok-num"), "number missing");
        assert!(out.contains("tok-com"), "comment missing");
    }

    #[test]
    fn mermaid_block_becomes_div() {
        let html = "<pre><code class=\"language-mermaid\">flowchart LR\n  A[\"code.asm\"] --&gt; B[\"cpu\"]\n</code></pre>";
        let out = highlight_html(html);
        println!("{out}");
        assert!(
            out.contains("<div class=\"mermaid\">"),
            "mermaid div missing"
        );
        // Escaped in the HTML source; textContent decodes it back for Mermaid.
        assert!(
            out.contains("A[&quot;code.asm&quot;] --&gt; B[&quot;cpu&quot;]"),
            "source not preserved"
        );
        assert!(!out.contains("tok-"), "mermaid must not be highlighted");
    }
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}
