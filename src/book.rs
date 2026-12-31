use crate::docs::{Doc, Docs, TocItem};
use crate::layout::escape_html;
use std::collections::BTreeMap;

const MERMAID_SCRIPT: &str =
    r#"<script src="https://cdn.jsdelivr.net/npm/mermaid@11.17.2/dist/mermaid.min.js"></script>"#;

const PRINT_SCRIPT: &str = r#"<script>
window.addEventListener("load", async function () {
  if (window.mermaid) {
    mermaid.initialize({
      startOnLoad: false,
      securityLevel: "strict",
      theme: "default"
    });
    try {
      var diagrams = Array.from(document.querySelectorAll(".mermaid"));
      if (diagrams.length) await mermaid.run({ nodes: diagrams });
    } catch (error) {
      console.error("Could not render book diagrams", error);
    }
  }
  window.setTimeout(function () { window.print(); }, 350);
}, { once: true });
</script>"#;

pub fn render(docs: &Docs) -> String {
    let contents = render_contents(&docs.docs);
    let chapters = render_chapters(docs);
    let appendix = render_appendix();
    let index = render_index(&docs.docs);
    let mermaid_script = if docs
        .docs
        .iter()
        .any(|doc| doc.html.contains("class=\"mermaid\""))
    {
        MERMAID_SCRIPT
    } else {
        ""
    };

    format!(
        r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <meta name="description" content="A print-ready book of the samlike documentation and complete C function reference.">
  <title>samlike handbook</title>
  <link rel="icon" type="image/png" sizes="64x64" href="/static/favicon.png?v=2">
  <link rel="stylesheet" href="/static/book.css">
</head>
<body>
  <header class="book-toolbar">
    <a class="back-link" href="/">Back to samlike</a>
    <span class="toolbar-hint">Choose Save as PDF in the print dialog to download.</span>
    <button type="button" onclick="window.print()">Print / Save as PDF</button>
  </header>
  <main class="book-sheet">
    <section class="book-cover" aria-labelledby="book-title">
      <img class="book-mark" src="/static/favicon.png?v=2" alt="">
      <p class="book-eyebrow">Project documentation</p>
      <h1 id="book-title">samlike</h1>
      <p class="book-subtitle">Emulator and assembler handbook</p>
      <p class="book-description">Guides, architecture, syntax, opcode reference, examples, project roadmap, and a complete C function reference.</p>
      <p class="cover-instructions screen-only">Your browser's print dialog will open. Choose <strong>Save as PDF</strong> to download the book.</p>
    </section>
    {contents}
    {chapters}
    {appendix}
    {index}
  </main>
  {mermaid_script}
  {print_script}
</body>
</html>"#,
        contents = contents,
        chapters = chapters,
        appendix = appendix,
        index = index,
        mermaid_script = mermaid_script,
        print_script = PRINT_SCRIPT,
    )
}

fn render_contents(docs: &[Doc]) -> String {
    let mut html = String::from(
        r#"<section class="book-contents" id="contents">
  <p class="book-eyebrow">Start here</p>
  <h1>Contents</h1>
  <nav aria-label="Book contents"><ol class="contents-chapters">"#,
    );

    for (index, doc) in docs.iter().enumerate() {
        let chapter_id = chapter_id(doc);
        html.push_str(&format!(
            "<li><a class=\"contents-chapter\" href=\"#{chapter_id}\">\
             <span class=\"contents-number\">Chapter {number:02}</span>\
             <span>{title}</span></a>",
            chapter_id = escape_html(&chapter_id),
            number = index + 1,
            title = escape_html(&doc.title),
        ));
        if !doc.toc.is_empty() {
            html.push_str("<ol class=\"contents-sections\">");
            for item in &doc.toc {
                let class = if item.level == 3 {
                    " class=\"contents-subsection\""
                } else {
                    ""
                };
                html.push_str(&format!(
                    "<li{class}><a href=\"#{target}\">{title}</a></li>",
                    target = escape_html(&section_id(doc, item)),
                    title = escape_html(&item.title),
                ));
            }
            html.push_str("</ol>");
        }
        html.push_str("</li>");
    }

    html.push_str(
        "<li><a class=\"contents-chapter\" href=\"#appendix-c-functions\">\
         <span class=\"contents-number\">Appendix A</span>\
         <span>C source function reference</span></a>\
         <ol class=\"contents-sections\">",
    );
    for file in C_SOURCE_FILES {
        let count = file.functions.len();
        let description = if count == 1 {
            "1 function".to_string()
        } else if count == 0 {
            "no function definitions".to_string()
        } else {
            format!("{count} functions")
        };
        html.push_str(&format!(
            "<li><a href=\"#{target}\">{path} <span class=\"contents-detail\">({description})</span></a></li>",
            target = escape_html(&source_file_id(file.path)),
            path = escape_html(file.path),
        ));
    }
    html.push_str("</ol></li>");
    html.push_str("</ol></nav></section>");
    html
}

fn render_chapters(docs: &Docs) -> String {
    let mut html = String::new();
    for (index, doc) in docs.docs.iter().enumerate() {
        html.push_str(&format!(
            "<article class=\"book-chapter\" id=\"{chapter_id}\">\
             <p class=\"chapter-kicker\">Chapter {number:02}</p>{content}</article>",
            chapter_id = escape_html(&chapter_id(doc)),
            number = index + 1,
            content = book_doc_html(doc, &docs.docs),
        ));
    }
    html
}

fn book_doc_html(doc: &Doc, all_docs: &[Doc]) -> String {
    let mut html = doc.html.clone();

    for item in &doc.toc {
        let old_id = format!("id=\"{}\"", escape_html(&item.id));
        let new_id = format!("id=\"{}\"", escape_html(&section_id(doc, item)));
        html = html.replace(&old_id, &new_id);

        let old_href = format!("href=\"#{}\"", escape_html(&item.id));
        let new_href = format!("href=\"#{}\"", escape_html(&section_id(doc, item)));
        html = html.replace(&old_href, &new_href);
    }

    for target_doc in all_docs {
        let target_chapter = chapter_id(target_doc);
        let mut routes = vec![target_doc.slug.clone()];
        routes.push(format!("/docs/{}", target_doc.slug));

        for route in routes {
            for item in &target_doc.toc {
                let old_href = format!("href=\"{}#{}\"", route, escape_html(&item.id));
                let new_href = format!("href=\"#{}\"", escape_html(&section_id(target_doc, item)));
                html = html.replace(&old_href, &new_href);
            }
            let old_href = format!("href=\"{}\"", route);
            let new_href = format!("href=\"#{}\"", escape_html(&target_chapter));
            html = html.replace(&old_href, &new_href);
        }
    }

    html.replace(
        "href=\"../samlike\"",
        "href=\"https://github.com/net-4/samlike\"",
    )
}

fn render_appendix() -> String {
    let function_count: usize = C_SOURCE_FILES.iter().map(|file| file.functions.len()).sum();
    let mut html = format!(
        r#"<section class="book-appendix" id="appendix-c-functions">
  <p class="chapter-kicker">Appendix A</p>
  <h1>C source function reference</h1>
  <p class="appendix-intro">An exhaustive inventory of the {function_count} function definitions in the seven tracked C source files. Internal helpers and test functions are included. Files without function definitions are listed explicitly.</p>
  <div class="appendix-files">"#,
    );

    for file in C_SOURCE_FILES {
        html.push_str(&format!(
            "<section class=\"appendix-file\" aria-labelledby=\"{file_id}\">\
             <h2 id=\"{file_id}\"><code>{path}</code></h2>",
            file_id = escape_html(&source_file_id(file.path)),
            path = escape_html(file.path),
        ));
        if file.functions.is_empty() {
            html.push_str("<p class=\"c-no-functions\">No function definitions in this file.</p>");
        } else {
            html.push_str(
                "<table class=\"function-reference\"><thead><tr>\
                 <th scope=\"col\">Function</th><th scope=\"col\">Purpose</th>\
                 </tr></thead><tbody>",
            );
            for (name, purpose) in file.functions {
                html.push_str(&format!(
                    "<tr><th scope=\"row\"><code id=\"{function_id}\">{name}()</code></th>\
                     <td>{purpose}</td></tr>",
                    function_id = escape_html(&source_function_id(file.path, name)),
                    name = escape_html(name),
                    purpose = escape_html(purpose),
                ));
            }
            html.push_str("</tbody></table>");
        }
        html.push_str("</section>");
    }

    html.push_str("</div></section>");
    html
}

fn render_index(docs: &[Doc]) -> String {
    let mut entries = Vec::new();
    for (index, doc) in docs.iter().enumerate() {
        let chapter = format!("Chapter {:02}, {}", index + 1, doc.title);
        entries.push(IndexEntry {
            term: doc.title.clone(),
            chapter: chapter.clone(),
            target: chapter_id(doc),
        });
        for item in &doc.toc {
            entries.push(IndexEntry {
                term: item.title.clone(),
                chapter: chapter.clone(),
                target: section_id(doc, item),
            });
        }
    }
    entries.push(IndexEntry {
        term: "C source function reference".to_string(),
        chapter: "Appendix A".to_string(),
        target: "appendix-c-functions".to_string(),
    });
    for file in C_SOURCE_FILES {
        entries.push(IndexEntry {
            term: file.path.to_string(),
            chapter: "Appendix A, C source files".to_string(),
            target: source_file_id(file.path),
        });
        for (name, _) in file.functions {
            entries.push(IndexEntry {
                term: name.to_string(),
                chapter: format!("Appendix A, {}", file.path),
                target: source_function_id(file.path, name),
            });
        }
    }
    entries.sort_by(|a, b| {
        a.term
            .to_lowercase()
            .cmp(&b.term.to_lowercase())
            .then_with(|| a.chapter.cmp(&b.chapter))
    });

    let mut groups: BTreeMap<char, Vec<IndexEntry>> = BTreeMap::new();
    for entry in entries {
        let initial = entry
            .term
            .chars()
            .find(|ch| ch.is_alphanumeric())
            .map(|ch| ch.to_ascii_uppercase())
            .unwrap_or('#');
        groups.entry(initial).or_default().push(entry);
    }

    let mut html = String::from(
        r#"<section class="book-index" id="subject-index">
  <p class="book-eyebrow">Reference</p>
  <h1>Index</h1>
  <p class="index-intro">Alphabetical index of chapters and section headings. Entries link to their place in this book.</p>
  <div class="index-grid">"#,
    );
    for (letter, entries) in groups {
        html.push_str(&format!(
            "<section class=\"index-group\"><h2>{}</h2><ul>",
            escape_html(&letter.to_string())
        ));
        for entry in entries {
            html.push_str(&format!(
                "<li><a href=\"#{target}\">{term}</a>\
                 <span class=\"index-context\">{chapter}</span></li>",
                target = escape_html(&entry.target),
                term = escape_html(&entry.term),
                chapter = escape_html(&entry.chapter),
            ));
        }
        html.push_str("</ul></section>");
    }
    html.push_str("</div></section>");
    html
}

struct IndexEntry {
    term: String,
    chapter: String,
    target: String,
}

fn chapter_id(doc: &Doc) -> String {
    format!("chapter-{}", doc.slug)
}

fn section_id(doc: &Doc, item: &TocItem) -> String {
    format!("{}-{}", chapter_id(doc), item.id)
}

fn source_file_id(path: &str) -> String {
    format!("appendix-file-{}", id_fragment(path))
}

fn source_function_id(path: &str, name: &str) -> String {
    format!(
        "appendix-function-{}-{}",
        id_fragment(path),
        id_fragment(name)
    )
}

fn id_fragment(value: &str) -> String {
    let mut result = String::new();
    let mut pending_dash = false;
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            if pending_dash && !result.is_empty() {
                result.push('-');
            }
            result.push(ch.to_ascii_lowercase());
            pending_dash = false;
        } else {
            pending_dash = true;
        }
    }
    result
}

struct CSourceFile {
    path: &'static str,
    functions: &'static [(&'static str, &'static str)],
}

const C_SOURCE_FILES: &[CSourceFile] = &[
    CSourceFile {
        path: "cpu.c",
        functions: &[
            ("sam_flags_new", "Returns a new flags structure with every flag cleared."),
            ("sam_cpu_new", "Creates a CPU with initialized flags, signals, instruction pointer, memory, and registers."),
            ("sam_cpu_emulate", "Sets the stack pointer and executes instructions until the CPU stop signal is set."),
            ("_emulate_one", "Fetches and executes one opcode, updating CPU registers, memory, flags, stack, and control flow as required."),
            ("_stack_push1", "Writes one byte at the current stack address and decrements the stack pointer."),
            ("_stack_push2", "Pushes two bytes using the one-byte helper and asserts the expected stack-pointer change."),
            ("_stack_push4", "Pushes four bytes using the two-byte helper and asserts the expected stack-pointer change."),
            ("_ispl", "Splits a 32-bit integer into four bytes according to the configured memory endianness."),
            ("_ijin", "Combines four bytes into a 32-bit integer according to the configured memory endianness."),
            ("_ijin2", "Combines two bytes into an integer according to the configured memory endianness."),
            ("_stack_pop1", "Advances the stack pointer and reads one byte from the stack."),
            ("_stack_pop2", "Pops two bytes into a two-byte value and asserts the expected stack-pointer change."),
            ("_stack_pop4", "Pops four bytes into a four-byte value and asserts the expected stack-pointer change."),
            ("_next4", "Consumes the next four instruction bytes and returns them as a four-byte value."),
            ("_next2", "Consumes the next two instruction bytes and returns them as a two-byte value."),
            ("sam_cpu_append_insts", "Copies an encoded instruction into the destination buffer and returns the pointer after the copied bytes."),
        ],
    },
    CSourceFile {
        path: "opcodes.c",
        functions: &[
            ("sam_opc_movi", "Encodes a register load with a 32-bit immediate value."),
            ("sam_opc_movrr", "Encodes a move from one register to another."),
            ("sam_opc_movrma", "Encodes a load from an absolute memory address into a register."),
            ("sam_opc_movrma_am", "Encodes a load from an absolute address plus a scaled offset (p × q)."),
            ("sam_opc_movrrma", "Encodes a load from the memory address held in a register."),
            ("sam_opc_movrrma_am", "Encodes a load from a register-held base address plus a scaled offset (p × q)."),
            ("sam_opc_ret", "Encodes the one-byte return instruction."),
            ("sam_opc_nop", "Encodes the one-byte no-operation instruction."),
            ("sam_opc_pushr", "Encodes a push of the lowest byte of a register."),
            ("sam_opc_pushr2", "Encodes a push of all four bytes of a register."),
            ("sam_opc_pushi", "Encodes a push of a one-byte immediate."),
            ("sam_opc_popr", "Encodes a pop of one byte into a register."),
            ("sam_opc_popr2", "Encodes a pop of four bytes into a register."),
            ("sam_opc_jumpabs", "Encodes an absolute jump to a 16-bit address."),
            ("sam_opc_addrr", "Encodes addition of one register into another."),
            ("sam_opc_subrr", "Encodes subtraction of one register from another."),
            ("sam_opc_addi", "Encodes addition of a one-byte immediate to a register."),
            ("sam_opc_addi2", "Encodes addition of a 32-bit immediate to a register."),
            ("sam_opc_subi", "Encodes subtraction of a one-byte immediate from a register."),
            ("sam_opc_subi2", "Encodes subtraction of a 32-bit immediate from a register."),
            ("sam_opc_cmprr", "Encodes a comparison of two registers."),
            ("sam_opc_cmpri", "Encodes a comparison of a register with a one-byte immediate."),
            ("sam_opc_jz", "Encodes a jump taken when the zero flag is set."),
            ("sam_opc_jnz", "Encodes a jump taken when the zero flag is clear."),
            ("sam_opc_call", "Encodes a call to a 16-bit absolute address."),
            ("sam_opc_exit", "Encodes the one-byte instruction that stops CPU emulation."),
            ("sam_opc_lear", "Encodes a register-to-register address calculation."),
            ("sam_opc_learpmaam", "Encodes a base-register address calculation with a scaled positive offset."),
            ("sam_opc_learmmaam", "Encodes a base-register address calculation with a scaled negative offset."),
        ],
    },
    CSourceFile {
        path: "samcode/samcode.c",
        functions: &[],
    },
    CSourceFile {
        path: "samcode/state.c",
        functions: &[
            ("sc_new", "Builds assembler state around the source and CPU, initializes the label table, and sets data/text memory cursors."),
            ("sc_preprocess", "Scans source sections and labels before assembly, recording label addresses and calculating instruction/data sizes."),
            ("sc_names_new", "Creates an empty label-name table with its initial capacity."),
            ("sc_init", "Processes source lines into data and encoded instructions after checking that preprocessing initialized the global state."),
            ("_sc_init_line", "Parses the current line, handles section switches and labels, then dispatches to the data or text parser."),
            ("_sc_init_getline_end", "Finds the end of the current source line."),
            ("_sc_skip_wsp", "Advances a pointer past spaces, tabs, and newlines."),
            ("_next_label", "Finds label or section boundaries and stores the label-end pointer in a shared parsing buffer."),
            ("_sc_addname", "Adds a label and its address to the state table, or updates an existing label."),
            ("_str_startswith", "Checks whether one string begins with a given prefix."),
            ("_str_getnextc_withf", "Finds a delimiter outside quoted text, honoring escaped characters and an optional end pointer."),
            ("_skil_data", "Parses db values and quoted strings in the data section and writes their bytes to memory."),
            ("_skil_text", "Parses supported text instructions and appends their encoded bytes, resolving registers, addresses, and labels."),
            ("_str_makenum", "Parses a decimal number from a bounded character range and reports invalid digits or overflow."),
            ("_op_data_strtobytes", "Copies the contents of a quoted data string byte-by-byte into the data segment."),
            ("_resolve_register", "Maps register spellings such as r0, rsp, and rbp to register enum values."),
            ("_sc_getname", "Looks up a label address and reports the name-not-found error when absent."),
            ("_getline_ptrs", "Sets pointers to the beginning and end of a source line."),
            ("_pp_size_mov", "Calculates the encoded byte length of a mov form during preprocessing."),
            ("_pp_size_lea", "Calculates the encoded byte length of a lea form during preprocessing."),
            ("_pp_size_add", "Returns the encoded byte length of add or add2 during preprocessing."),
            ("_pp_size_sub", "Returns the encoded byte length of sub or sub2 during preprocessing."),
            ("_pp_size_pop", "Returns the encoded byte length of pop or pop2 during preprocessing."),
            ("_pp_size_push", "Returns the encoded byte length of push or push2 during preprocessing."),
            ("_pp_size_data_db", "Counts the bytes emitted by numeric and quoted-string db values."),
            ("_pr_n", "Prints a bounded character range followed by a newline for debugging."),
            ("_strip_comments", "Blanks a ; comment to the end of the line, ignoring semicolons inside quoted strings."),
            ("_str_strdup", "Returns a heap-allocated copy of a string."),
        ],
    },
    CSourceFile {
        path: "samlike.c",
        functions: &[],
    },
    CSourceFile {
        path: "sammem.c",
        functions: &[
            ("sammem_new", "Returns a zero-initialized memory block."),
            ("sammem_reg_new", "Returns a zero-initialized register bank."),
        ],
    },
    CSourceFile {
        path: "tests/test.c",
        functions: &[
            ("_read_file", "Reads a whole file into a newly allocated, NUL-terminated buffer and reports basic I/O failures."),
            ("test1", "Builds a CPU instruction sequence directly, exercises control flow and arithmetic, then prints memory and registers."),
            ("test2", "Reads an assembly file, preprocesses and assembles it, dumps labels/memory, runs the CPU, and prints registers."),
            ("main", "Stores argc/argv for the test helpers and runs test2."),
        ],
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn appendix_covers_every_tracked_c_file_and_function_anchor() {
        let contents = render_contents(&[]);
        let appendix = render_appendix();
        let index = render_index(&[]);
        let function_count: usize = C_SOURCE_FILES.iter().map(|file| file.functions.len()).sum();

        assert_eq!(C_SOURCE_FILES.len(), 7);
        assert_eq!(function_count, 79);
        assert!(contents.contains("Appendix A"));
        assert!(appendix.contains("the 79 function definitions"));

        let mut ids = HashSet::new();
        for file in C_SOURCE_FILES {
            let file_id = source_file_id(file.path);
            assert!(
                ids.insert(file_id.clone()),
                "duplicate source id: {file_id}"
            );
            assert!(contents.contains(&format!("href=\"#{file_id}\"")));
            assert!(appendix.contains(&format!("id=\"{file_id}\"")));

            if file.functions.is_empty() {
                assert!(appendix.contains("No function definitions in this file."));
            }

            for (name, _) in file.functions {
                let function_id = source_function_id(file.path, name);
                assert!(
                    ids.insert(function_id.clone()),
                    "duplicate function id: {function_id}"
                );
                assert!(appendix.contains(&format!("id=\"{function_id}\"")));
                assert!(index.contains(&format!("href=\"#{function_id}\"")));
            }
        }
    }
}
