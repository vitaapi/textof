//! Tests for Markdown parsing and HTML rendering.

use super::*;

#[test]
fn renders_gfm_extensions() {
    let markdown = "# Title\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\n- [x] done\n";
    let html = render_markdown(markdown).unwrap();

    assert!(html.contains(r#"<h1 id="textof-header-title">Title"#));
    assert!(html.contains("<table>"));
    assert!(html.contains("type=\"checkbox\""));
    assert!(html.contains("checked=\"\""));
}

#[test]
fn replaces_mermaid_blocks_with_images() {
    let markdown = "```mermaid\ngraph TD;\n  A-->B;\n```\n";
    let html = render_markdown(markdown).unwrap();

    assert!(html.contains("<figure class=\"textof-mermaid\">"));
    assert!(html.contains("mermaid.ink/svg/"));
    assert!(!html.contains("language-mermaid"));
    assert!(
        !html.contains("loading=\"lazy\""),
        "the paginator must be able to measure Mermaid images"
    );
}

#[test]
fn extracts_document_title() {
    assert_eq!(
        document_title("intro\n\n# Hello *world*\n"),
        Some("Hello world".to_owned())
    );
    assert_eq!(document_title("```\n# not a title\n```\n"), None);
    assert_eq!(document_title("## Second level only\n"), None);
}

#[test]
fn extracts_titles_with_commonmark_edge_cases() {
    assert_eq!(document_title("# C#\n"), Some("C#".to_owned()));
    assert_eq!(document_title("Title\n=====\n"), Some("Title".to_owned()));
    assert_eq!(document_title("    # indented code\n"), None);
    assert_eq!(
        document_title("````\n# hidden\n````\n# Visible\n"),
        Some("Visible".to_owned())
    );
}

#[test]
fn escapes_html_entities() {
    assert_eq!(
        escape_html(r#"<title>& "quotes" 'apostrophes'"#),
        "&lt;title&gt;&amp; &quot;quotes&quot; &#39;apostrophes&#39;"
    );
}

#[test]
fn mermaid_url_is_url_safe() {
    let url = mermaid_image_url("graph TD;\nA-->B;");
    let encoded = url
        .strip_prefix(MERMAID_ENDPOINT)
        .expect("Mermaid URL should start with the endpoint")
        .trim_start_matches('/')
        .split('?')
        .next()
        .expect("Mermaid URL should contain an encoded payload");

    assert!(!encoded.is_empty());
    assert!(!encoded.contains('/'));
    assert!(!encoded.contains('+'));
}

#[test]
fn splits_pages_on_standalone_separators() {
    let pages = split_pages("First page\n\n---\n\nSecond page\n");

    assert_eq!(pages.len(), 2);
    assert!(pages[0].contains("First page"));
    assert!(pages[1].contains("Second page"));
    assert!(!pages[0].contains(PAGE_SEPARATOR));
}

#[test]
fn ignores_page_separators_inside_fences_and_setext_headings() {
    let pages = split_pages("```\n---\n```\n\n---\n\nTitle\n---\n\nBody\n");

    assert_eq!(pages.len(), 2);
    assert!(pages[0].contains("```\n---\n```"));
    assert!(pages[1].contains("Title\n---\n\nBody"));
}

#[test]
fn ignores_page_separators_in_indented_code() {
    let pages = split_pages("    ---\n    ---\n");

    assert_eq!(pages.len(), 1);
    assert!(pages[0].contains("    ---"));
}

#[test]
fn accepts_trailing_spaces_on_page_separators() {
    let pages = split_pages("First page\n\n---   \n\nSecond page\n");

    assert_eq!(pages.len(), 2);
    assert!(pages[0].contains("First page"));
    assert!(pages[1].contains("Second page"));
}

#[test]
fn ignores_block_quoted_separators() {
    let pages = split_pages("> ---\n\n---\n\nSecond page\n");

    assert_eq!(pages.len(), 2);
    assert!(pages[0].contains("> ---"));
    assert!(pages[1].contains("Second page"));
}

#[test]
fn requires_the_full_opening_fence_length_to_close() {
    let pages = split_pages("````\n```\n---\n````\n\n---\n\nNext\n");

    assert_eq!(pages.len(), 2);
    assert!(pages[0].contains("---"));
    assert!(pages[1].contains("Next"));
}

#[test]
fn fence_rules_match_commonmark() {
    let fence = Fence::open("```rust").expect("a backtick fence should open");
    assert!(!fence.closes("``` not a close"));
    assert!(fence.closes("```   "));
    assert!(Fence::open("   ```").is_some());
    assert!(Fence::open("    ```").is_none());

    let four = Fence::open("````").expect("a four-backtick fence should open");
    assert!(!four.closes("```"));
    assert!(four.closes("`````"));

    assert!(
        Fence::open("``` `code`").is_none(),
        "a backtick info string may not contain backticks"
    );
    assert!(
        Fence::open("~~~ `code`").is_some(),
        "tilde fences allow backticks in the info string"
    );
}

#[test]
fn builds_title_page_toc_and_numbered_pages() {
    let markdown = "\
---
author: Ivan Petrov
place: Moscow
conference: RustConf
topic: Markdown to HTML
---

# Introduction

Text.

---

## Details

More.
";

    let document =
        build_paginated_body(markdown, "gost-2017", DEFAULT_LANG).expect("document should render");
    let html = &document.html;

    assert!(html.contains("<section class=\"textof-page textof-title-page\" data-page=\"1\">"));
    assert!(html.contains("<p class=\"textof-title-conference\">RustConf</p>"));
    assert!(html.contains("<h1 class=\"textof-title-topic\">Markdown to HTML</h1>"));
    assert!(html.contains("<p class=\"textof-title-author\">Ivan Petrov</p>"));
    assert!(html.contains("<p class=\"textof-title-place\">Moscow</p>"));

    let title_start = html.find("textof-title-page").unwrap();
    let toc_start = html.find("textof-toc-page").unwrap();
    assert!(!html[title_start..toc_start].contains("textof-page-number"));

    assert!(html.contains("<section class=\"textof-page textof-toc-page\" data-page=\"2\">"));
    assert!(html.contains("textof-toc-heading\">Содержание</h1>"));
    assert!(html.contains("aria-label=\"Page 2\">2</footer>"));
    assert!(html.contains("href=\"#textof-header-p1-introduction\""));
    assert!(html.contains("href=\"#textof-header-p2-details\""));
    assert!(html.contains("<span class=\"textof-toc-page\">3</span>"));
    assert!(html.contains("<span class=\"textof-toc-page\">4</span>"));

    assert!(html.contains("<section class=\"textof-page\" data-page=\"3\">"));
    assert!(html.contains("aria-label=\"Page 3\">3</footer>"));
    assert!(html.contains("<section class=\"textof-page\" data-page=\"4\">"));
    assert!(html.contains("aria-label=\"Page 4\">4</footer>"));
}

#[test]
fn renders_each_author_line_separately() {
    let markdown = "\
---
author: Ivan Petrov
author: Anna Petrova
---

Text.
";
    let document =
        build_paginated_body(markdown, "gost-2017", DEFAULT_LANG).expect("document should render");

    assert!(document.html.contains(
        "<p class=\"textof-title-author\">Ivan Petrov</p>\n\
         <p class=\"textof-title-author\">Anna Petrova</p>"
    ));
}

#[test]
fn renders_inline_markdown_in_title_page_fields() {
    let markdown = "\
---
conference: **RustConf**
topic: A *Markdown* [report](https://example.com)
author: **Ivan** Petrov
place: `Moscow`
---

Text.
";
    let document =
        build_paginated_body(markdown, "gost-2017", "en").expect("document should render");
    let html = &document.html;

    assert!(html.contains("<p class=\"textof-title-conference\"><strong>RustConf</strong></p>"));
    assert!(html.contains(
        "<h1 class=\"textof-title-topic\">A <em>Markdown</em> \
         <a href=\"https://example.com\">report</a></h1>"
    ));
    assert!(html.contains("<p class=\"textof-title-author\"><strong>Ivan</strong> Petrov</p>"));
    assert!(html.contains("<p class=\"textof-title-place\"><code>Moscow</code></p>"));
}

#[test]
fn escapes_raw_html_in_title_page_fields() {
    let markdown = "---\ntopic: <script>alert(1)</script>\n---\n\nText.\n";
    let document =
        build_paginated_body(markdown, "gost-2017", "en").expect("document should render");

    assert!(!document.html.contains("<script>alert(1)</script>"));
    assert!(
        document
            .html
            .contains("&lt;script&gt;alert(1)&lt;/script&gt;")
    );
}

#[test]
fn renders_title_page_fields_from_the_document_language() {
    let markdown = "\
---
ученик: Анна Петрова
руководитель: Пётр Сидоров
тема: Отчёт
---

Text.
";
    let document =
        build_paginated_body(markdown, "gost-2017", "ru").expect("document should render");
    let html = &document.html;

    assert!(html.contains("<p class=\"textof-title-student\">Анна Петрова</p>"));
    assert!(html.contains("<p class=\"textof-title-supervisor\">Пётр Сидоров</p>"));
    assert!(html.contains("<h1 class=\"textof-title-topic\">Отчёт</h1>"));
}

#[test]
fn localizes_the_toc_heading() {
    assert_eq!(toc_heading("ru"), "Содержание");
    assert_eq!(toc_heading("ru-RU"), "Содержание");
    assert_eq!(toc_heading("en"), "Contents");
    assert_eq!(toc_heading("en-US"), "Contents");
    assert_eq!(toc_heading("de"), "Contents");
}

#[test]
fn renders_an_english_toc_when_requested() {
    let document =
        build_paginated_body("# Introduction\n", "github", "en").expect("document should render");
    let html = &document.html;

    assert!(html.contains("textof-toc-heading\">Contents</h1>"));
    assert!(html.contains("aria-label=\"Contents\""));
    assert!(!html.contains("Содержание"));
}

#[test]
fn numbers_pages_from_one_without_a_title_page() {
    let document = build_paginated_body("# First\n\n---\n\n# Second\n", "github", DEFAULT_LANG)
        .expect("document should render");
    let html = &document.html;

    assert!(!html.contains("textof-title-page"));
    assert!(html.contains("<section class=\"textof-page textof-toc-page\" data-page=\"1\">"));
    assert!(html.contains("<section class=\"textof-page\" data-page=\"2\">"));
    assert!(html.contains("<section class=\"textof-page\" data-page=\"3\">"));
    assert!(html.contains("aria-label=\"Page 1\">1</footer>"));
    assert!(html.contains("aria-label=\"Page 3\">3</footer>"));
}

#[test]
fn content_without_title_or_headings_starts_on_page_one() {
    let document = build_paginated_body("Just text.\n", "github", DEFAULT_LANG)
        .expect("document should render");
    let html = &document.html;

    assert!(!document.html.contains("textof-title-page"));
    assert!(!html.contains("textof-toc-page"));
    assert!(html.contains("<section class=\"textof-page\" data-page=\"1\">"));
    assert!(html.contains("aria-label=\"Page 1\">1</footer>"));
}

#[test]
fn title_page_without_headings_still_starts_content_on_page_two() {
    let markdown = "---\nauthor: Ivan Petrov\n---\n\nJust text.\n";
    let document =
        build_paginated_body(markdown, "gost-2017", DEFAULT_LANG).expect("document should render");
    let html = &document.html;

    assert!(document.html.contains("textof-title-page"));
    assert!(!html.contains("textof-toc-page"));
    assert!(html.contains("<section class=\"textof-page\" data-page=\"2\">"));
    assert!(html.contains("aria-label=\"Page 2\">2</footer>"));
}

#[test]
fn title_only_document_has_no_blank_content_page() {
    let markdown = "---\nauthor: Ivan Petrov\n---\n";
    let document =
        build_paginated_body(markdown, "gost-2017", DEFAULT_LANG).expect("document should render");
    let html = &document.html;

    assert!(html.contains("textof-title-page"));
    assert!(!html.contains("data-page=\"2\""));
    assert!(!html.contains("textof-page-number"));
}

#[test]
fn empty_document_keeps_one_page() {
    let document =
        build_paginated_body("", "github", DEFAULT_LANG).expect("document should render");

    assert!(!document.html.contains("textof-title-page"));
    assert!(
        document
            .html
            .contains("<section class=\"textof-page\" data-page=\"1\">")
    );
}

#[test]
fn injects_paginator_before_the_end_of_the_body() {
    let html = inject_paginator("<html><body><p>text</p></body></html>");
    let script = html
        .find("<script>")
        .expect("paginator script should be present");
    let body_end = html.find("</body>").expect("body should still be closed");

    assert!(script < body_end);
    assert!(html.contains("textof-paginated"));
}

#[test]
fn injects_paginator_into_a_template_without_a_body_tag() {
    let html = inject_paginator("<p>text</p>");

    assert!(html.starts_with("<p>text</p>"));
    assert!(html.contains("<script>"));
}

#[test]
fn template_root_matches_the_paginator_selector() {
    let template = include_str!("../../assets/template.html");

    assert!(template.contains(r#"class="textof-pages" id="textof-root""#));
    assert!(PAGINATOR_JS.contains(r#"getElementById("textof-root")"#));
    assert!(!PAGINATOR_JS.contains("body > main"));
}

#[test]
fn fills_template_once_without_rescanning_values() {
    let html = fill_template(
        "{{title}}|{{content}}|{{unknown}}",
        &[("title", "{{content}}"), ("content", "body")],
    );

    assert_eq!(html, "{{content}}|body|{{unknown}}");
}

#[test]
fn page_css_prints_the_same_sheets_the_paginator_built() {
    assert!(PAGED_CSS.contains("body.textof-paginated .textof-page"));
    assert!(PAGED_CSS.contains("height: 297mm"));
    assert!(PAGED_CSS.contains("size: A4"));
    assert!(PAGED_CSS.contains("margin: 0;"));
    assert!(PAGED_CSS.contains("overflow: hidden"));
    assert!(PAGED_CSS.contains(".textof-page.textof-page-overflow"));
    assert!(PAGED_CSS.contains("max-height: 220mm"));
    assert!(PAGED_CSS.contains(".textof-title-page .textof-title {\n    min-height: 0;"));
    assert!(!PAGED_CSS.contains("@bottom-center"));
}

#[test]
fn page_css_bounds_mermaid_diagrams_to_one_sheet() {
    assert!(PAGED_CSS.contains(".textof-mermaid img {"));
    assert!(PAGED_CSS.contains("max-height: 220mm"));
    assert!(PAGED_CSS.contains("width: auto"));
}

#[test]
fn paginator_splits_long_containers_at_the_boundary() {
    assert!(PAGINATOR_JS.contains("SPLITTABLE_CONTAINER"));
    assert!(PAGINATOR_JS.contains("OL: 1"));
    assert!(PAGINATOR_JS.contains("splitOversized(child, limit)"));
}
