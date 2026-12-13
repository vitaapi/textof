//! Markdown parsing and HTML document rendering.
//!
//! Built primarily on [`comrak`] with the GFM extensions enabled. Mermaid
//! blocks are served by <https://mermaid.ink>, so charts need no local
//! JavaScript runtime.

use std::fs;
use std::path::{Path, PathBuf};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use comrak::html::{ChildRendering, Context, format_document_with_formatter, format_node_default};
use comrak::nodes::{AstNode, Node, NodeHtmlBlock, NodeValue};
use comrak::options::Plugins;
use comrak::{Anchorizer, Arena, Options, format_html, parse_document};

use crate::assets::{self, DEFAULT_STYLE};
use crate::error::{Result, TextofError};
use crate::title_page::{TitlePage, parse_title_page, split_front_matter};

/// Public Mermaid rendering service used for fenced `mermaid` blocks.
pub const MERMAID_ENDPOINT: &str = "https://mermaid.ink/svg";

/// Value inserted into the template's `{{generator}}` placeholder.
pub const GENERATOR: &str = concat!("TEXTOF ", env!("CARGO_PKG_VERSION"));

/// Default document language used when none is provided.
pub const DEFAULT_LANG: &str = "ru";

/// Localized table-of-contents headings.
///
/// Only the primary language subtag is matched, so `ru-RU` uses the Russian
/// heading. Unknown languages fall back to English.
const TOC_HEADINGS: &[(&str, &str)] = &[("en", "Contents"), ("ru", "Содержание")];

/// Result of converting one Markdown file into an HTML file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvertResult {
    /// Markdown file that was read.
    pub input: PathBuf,
    /// HTML file that was written.
    pub output: PathBuf,
    /// Style sheet that was embedded in the document.
    pub style: String,
    /// Size of the generated HTML document in bytes.
    pub bytes: u64,
}

/// Builds the comrak options used for every document.
fn gfm_options() -> Options<'static> {
    gfm_options_with_header_prefix("textof-header-")
}

/// Builds comrak options with a custom prefix for generated heading IDs.
fn gfm_options_with_header_prefix(header_prefix: &str) -> Options<'static> {
    let mut options = Options::default();

    // Treat the leading `---` block as front matter; comrak omits it from the
    // output.
    options.extension.front_matter_delimiter = Some("---".to_owned());

    // GitHub Flavored Markdown.
    options.extension.strikethrough = true;
    options.extension.underline = true;
    options.extension.highlight = true;
    options.extension.subscript = true;
    options.extension.superscript = true;
    options.extension.table = true;
    options.extension.autolink = true;
    options.extension.tasklist = true;
    options.extension.footnotes = true;
    options.extension.math_code = true;
    options.extension.description_lists = true;

    // Render options
    options.render.r#unsafe = true;
    options.render.github_pre_lang = true;
    options.render.tasklist_classes = true;
    options.render.ignore_empty_links = true;

    // Useful stuff
    options.extension.header_id_prefix = Some(header_prefix.to_owned());
    options.extension.header_id_prefix_in_href = true;
    options.extension.cjk_friendly_emphasis = true;

    options.extension.shortcodes = true;

    options
}

/// Returns `true` when a code block is tagged as a Mermaid diagram.
fn is_mermaid_block(info: &str) -> bool {
    info.split_whitespace().next() == Some("mermaid")
}

/// Encodes Mermaid source into a `mermaid.ink` image URL.
fn mermaid_image_url(source: &str) -> String {
    let encoded = URL_SAFE_NO_PAD.encode(source.as_bytes());
    format!("{MERMAID_ENDPOINT}/{encoded}?theme=neutral")
}

/// Builds the HTML fragment that replaces a Mermaid code block.
///
/// The image is loaded eagerly: the paginator waits for images so it can
/// measure them, and a lazy image below the first screen would keep that wait
/// pending.
fn mermaid_html(source: &str) -> String {
    format!(
        "<figure class=\"textof-mermaid\">\
         <img src=\"{}\" alt=\"Mermaid diagram\">\
         </figure>\n",
        mermaid_image_url(source)
    )
}

/// Rewrites every fenced `mermaid` block in the parsed document into an image.
fn rewrite_mermaid_blocks<'a>(root: &'a AstNode<'a>) {
    for node in root.descendants() {
        let mut data = node.data.borrow_mut();
        let literal = match &mut data.value {
            NodeValue::CodeBlock(block) if is_mermaid_block(&block.info) => {
                std::mem::take(&mut block.literal)
            }
            _ => continue,
        };

        let mut block = NodeHtmlBlock::new(mermaid_html(&literal));
        // CommonMark HTML block type 7: a complete open/close tag block.
        block.block_type = 7;
        data.value = NodeValue::HtmlBlock(block);
    }
}

/// Converts Markdown into an HTML fragment (without the surrounding document).
///
/// This is useful for live previews and for embedding TEXTOF output in another
/// page. Use [`gather_into_html`] when a complete styled document is required.
pub fn render_markdown(markdown: &str) -> Result<String> {
    render_markdown_with_options(markdown, &gfm_options())
}

/// Renders Markdown with comrak options prepared by the caller.
fn render_markdown_with_options(markdown: &str, options: &Options<'_>) -> Result<String> {
    let arena = Arena::new();
    let root = parse_document(&arena, markdown, options);

    rewrite_mermaid_blocks(root);

    let mut buffer = String::new();
    format_html(root, options, &mut buffer)
        .map_err(|error| TextofError::Render(error.to_string()))?;

    Ok(buffer)
}

/// Builds comrak options for title-page values.
///
/// Fields support inline Markdown (emphasis, links, code), but raw HTML stays
/// escaped as it was before Markdown support was added.
fn title_field_options() -> Options<'static> {
    let mut options = gfm_options();
    // `unsafe` off would drop raw HTML behind a comment; escaping keeps the
    // text visible while making it inert.
    #[allow(deprecated)]
    {
        options.render.escape = true;
    }
    options
}

/// Formats title-page nodes without their surrounding paragraph tags.
///
/// A title field is placed inside a title-page `<p>` or `<h1>`, so rendering
/// the temporary Markdown paragraph as another `<p>` would produce invalid
/// nested markup.
fn format_title_field_node(
    context: &mut Context<()>,
    node: Node<'_>,
    entering: bool,
) -> std::result::Result<ChildRendering, std::fmt::Error> {
    if matches!(node.data().value, NodeValue::Paragraph) {
        Ok(ChildRendering::HTML)
    } else {
        format_node_default(context, node, entering)
    }
}

/// Renders one title-page field as inline Markdown.
fn render_title_field(value: &str) -> Result<String> {
    let options = title_field_options();
    let arena = Arena::new();
    let root = parse_document(&arena, value, &options);
    let plugins = Plugins::default();
    let mut html = String::new();

    format_document_with_formatter(
        root,
        &options,
        &mut html,
        &plugins,
        format_title_field_node,
        (),
    )
    .map_err(|error| TextofError::Render(error.to_string()))?;

    Ok(html.trim().to_owned())
}

/// Renders one page and collects the headings from the same syntax tree.
fn render_page(markdown: &str, header_prefix: &str) -> Result<(String, Vec<PageHeading>)> {
    let options = gfm_options_with_header_prefix(header_prefix);
    let arena = Arena::new();
    let root = parse_document(&arena, markdown, &options);

    rewrite_mermaid_blocks(root);
    let headings = collect_headings(root, header_prefix);

    let mut html = String::new();
    format_html(root, &options, &mut html)
        .map_err(|error| TextofError::Render(error.to_string()))?;

    Ok((html, headings))
}

/// Extracts the first level-one heading from a document.
///
/// Front matter is skipped. Because the same parser that renders the document
/// is used here, headings inside fenced code blocks are ignored and ATX closing
/// hashes are handled correctly. Returns `None` when there is no usable `# Heading`.
pub fn document_title(markdown: &str) -> Option<String> {
    let body = split_front_matter(markdown).map_or(markdown, |(_, body)| body);
    let options = gfm_options();
    let arena = Arena::new();
    let root = parse_document(&arena, body, &options);

    for node in root.descendants() {
        let data = node.data();
        let NodeValue::Heading(heading) = &data.value else {
            continue;
        };
        if heading.level != 1 {
            continue;
        }

        let text = node.collect_text();
        let text = text.trim();
        if !text.is_empty() {
            return Some(text.to_owned());
        }
    }

    None
}

/// Escapes raw text before it is placed in HTML.
///
/// This is used for values that bypass comrak, such as the document title,
/// table-of-contents text, style name, and language. comrak escapes the
/// document body and title-page fields itself.
fn escape_html(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());

    for ch in text.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(ch),
        }
    }

    escaped
}

/// A Markdown line that starts a new page when it is surrounded by blank lines.
const PAGE_SEPARATOR: &str = "---";

/// A fenced code block opener, using CommonMark fence rules.
#[derive(Clone, Copy)]
struct Fence {
    marker: char,
    len: usize,
}

impl Fence {
    /// Opens a fence indented by at most three spaces.
    fn open(line: &str) -> Option<Self> {
        let indent = line.len() - line.trim_start_matches(' ').len();
        if indent > 3 {
            return None;
        }

        let trimmed = &line[indent..];
        let marker = trimmed
            .chars()
            .next()
            .filter(|ch| matches!(ch, '`' | '~'))?;
        let len = trimmed.chars().take_while(|ch| *ch == marker).count();

        // A backtick fence's info string may not contain backticks; a line such
        // as ``` `code` is a paragraph, not a fence.
        if marker == '`' && trimmed[len..].contains('`') {
            return None;
        }

        (len >= 3).then_some(Self { marker, len })
    }

    /// Closes a fence with the same character, at least the opener length, and
    /// no trailing text. Trailing whitespace is allowed.
    fn closes(self, line: &str) -> bool {
        let indent = line.len() - line.trim_start_matches(' ').len();
        if indent > 3 {
            return false;
        }

        let trimmed = line[indent..].trim_end();
        let run = trimmed.chars().take_while(|ch| *ch == self.marker).count();

        run >= self.len && trimmed.chars().all(|ch| ch == self.marker)
    }
}

/// One heading collected for the generated table of contents.
struct PageHeading {
    level: u8,
    text: String,
    id: String,
}

/// A table-of-contents entry plus the content page that contains it.
struct TocEntry {
    level: u8,
    text: String,
    id: String,
    page_index: usize,
}

/// Generated page sections.
struct PaginatedBody {
    html: String,
}

/// Splits Markdown into pages at blank-line-delimited `---` lines.
///
/// Separators inside fenced code blocks, indented code blocks, and setext
/// heading underlines are left untouched. Empty pages caused by consecutive
/// separators are discarded when the document contains more than one page.
fn split_pages(markdown: &str) -> Vec<String> {
    let lines: Vec<&str> = markdown.lines().collect();
    let mut pages = Vec::new();
    let mut current = String::new();
    let mut fence: Option<Fence> = None;

    for (index, line) in lines.iter().enumerate() {
        if let Some(open) = fence {
            current.push_str(line);
            current.push('\n');

            if open.closes(line) {
                fence = None;
            }

            continue;
        }

        if let Some(open) = Fence::open(line) {
            fence = Some(open);
            current.push_str(line);
            current.push('\n');
            continue;
        }

        if is_page_separator(&lines, index) {
            pages.push(std::mem::take(&mut current));
            continue;
        }

        current.push_str(line);
        current.push('\n');
    }

    pages.push(current);

    if pages.len() > 1 {
        pages.retain(|page| !page.trim().is_empty());
    }

    if pages.is_empty() {
        pages.push(String::new());
    }

    pages
}

/// Returns `true` for a `---` line that starts a new page.
///
/// The separator must be indented by at most three spaces and surrounded by
/// blank lines. This keeps setext underlines and indented code blocks intact.
fn is_page_separator(lines: &[&str], index: usize) -> bool {
    let line = lines[index];
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 || line.trim_end() != PAGE_SEPARATOR {
        return false;
    }

    let blank_before = index == 0 || lines[index - 1].trim().is_empty();
    let blank_after = index + 1 == lines.len() || lines[index + 1].trim().is_empty();

    blank_before && blank_after
}

/// Collects headings and their comrak-compatible IDs from a parsed page.
fn collect_headings<'a>(root: &'a AstNode<'a>, header_prefix: &str) -> Vec<PageHeading> {
    let mut anchorizer = Anchorizer::new();
    let mut headings = Vec::new();

    for node in root.descendants() {
        let data = node.data();
        let NodeValue::Heading(heading) = &data.value else {
            continue;
        };
        let level = heading.level;

        let text = node.collect_text();
        let text = text.trim();
        if text.is_empty() {
            continue;
        }

        headings.push(PageHeading {
            level,
            text: text.to_owned(),
            id: format!("{header_prefix}{}", anchorizer.anchorize(text)),
        });
    }

    headings
}

/// Builds the paginated document body, including title page and contents.
fn build_paginated_body(markdown: &str, style: &str, lang: &str) -> Result<PaginatedBody> {
    let title_page = parse_title_page(markdown, lang).filter(|page| !page.is_empty());
    let body_markdown = split_front_matter(markdown).map_or(markdown, |(_, body)| body);
    let mut pages = split_pages(body_markdown);
    pages.retain(|page| !page.trim().is_empty());

    // A title-only document needs no blank content sheet. A completely empty
    // document still gets one sheet so the result is not an empty page body.
    if pages.is_empty() && title_page.is_none() {
        pages.push(String::new());
    }

    let mut toc = Vec::new();
    let mut rendered_pages = Vec::with_capacity(pages.len());

    for (index, page) in pages.iter().enumerate() {
        let header_prefix = format!("textof-header-p{}-", index + 1);
        let (html, headings) = render_page(page, &header_prefix)?;

        toc.extend(headings.into_iter().map(|heading| TocEntry {
            level: heading.level,
            text: heading.text,
            id: heading.id,
            page_index: index,
        }));

        rendered_pages.push(html);
    }

    let has_title_page = title_page.is_some();
    let title_pages = usize::from(has_title_page);
    let toc_pages = usize::from(!toc.is_empty());
    let first_content_page = 1 + title_pages + toc_pages;

    let mut html = String::new();

    if let Some(title_page) = &title_page {
        html.push_str(&render_title_page(title_page, style)?);
    }

    if !toc.is_empty() {
        let toc_page = title_pages + 1;
        html.push_str(&render_toc_page(
            &toc,
            toc_page,
            first_content_page,
            style,
            lang,
        ));
    }

    for (index, page) in rendered_pages.iter().enumerate() {
        let page_number = first_content_page + index;
        html.push_str(&render_page_section(
            page,
            page_number,
            PageKind::Content,
            style,
        ));
    }

    Ok(PaginatedBody { html })
}

/// Renders the title page from front-matter metadata. It has no page number.
fn render_title_page(title_page: &TitlePage, style: &str) -> Result<String> {
    let mut blocks = String::new();

    if let Some(conference) = &title_page.conference {
        blocks.push_str(&format!(
            "<p class=\"textof-title-conference\">{}</p>\n",
            render_title_field(conference)?
        ));
    }

    if let Some(topic) = &title_page.topic {
        blocks.push_str(&format!(
            "<h1 class=\"textof-title-topic\">{}</h1>\n",
            render_title_field(topic)?
        ));
    }

    let mut meta = String::new();
    for (class, value) in [
        ("textof-title-author", &title_page.author),
        ("textof-title-student", &title_page.student),
        ("textof-title-supervisor", &title_page.supervisor),
    ] {
        if let Some(value) = value {
            for line in value.lines() {
                meta.push_str(&format!(
                    "<p class=\"{class}\">{}</p>\n",
                    render_title_field(line)?
                ));
            }
        }
    }
    if let Some(place) = &title_page.place {
        meta.push_str(&format!(
            "<p class=\"textof-title-place\">{}</p>\n",
            render_title_field(place)?
        ));
    }
    if !meta.is_empty() {
        blocks.push_str(&format!(
            "<div class=\"textof-title-meta\">\n{meta}</div>\n"
        ));
    }

    Ok(render_page_section(
        &format!("<div class=\"textof-title\">\n{blocks}</div>\n"),
        1,
        PageKind::Title,
        style,
    ))
}

/// Returns the localized table-of-contents heading for `lang`.
fn toc_heading(lang: &str) -> &'static str {
    let primary = lang.split(['-', '_']).next().unwrap_or(lang);

    TOC_HEADINGS
        .iter()
        .find(|(code, _)| code.eq_ignore_ascii_case(primary))
        .map_or("Contents", |(_, heading)| heading)
}

/// Renders the generated table of contents, including page numbers.
fn render_toc_page(
    entries: &[TocEntry],
    page_number: usize,
    first_content_page: usize,
    style: &str,
    lang: &str,
) -> String {
    let mut items = String::new();

    for entry in entries {
        let level = entry.level.clamp(1, 6);
        let page = first_content_page + entry.page_index;
        items.push_str(&format!(
            "<li class=\"textof-toc-entry textof-toc-level-{level}\">\
             <a href=\"#{}\">\
             <span class=\"textof-toc-title\">{}</span>\
             <span class=\"textof-toc-page\">{page}</span>\
             </a></li>\n",
            escape_html(&entry.id),
            escape_html(&entry.text)
        ));
    }

    let heading = toc_heading(lang);
    let contents = format!(
        "<nav class=\"textof-toc\" aria-label=\"{heading}\">\n\
         <h1 class=\"textof-toc-heading\">{heading}</h1>\n\
         <ol class=\"textof-toc-list\">\n{items}</ol>\n\
         </nav>\n"
    );

    render_page_section(&contents, page_number, PageKind::Toc, style)
}

/// The kind of generated page, which determines its CSS class and numbering.
#[derive(Clone, Copy)]
enum PageKind {
    Title,
    Toc,
    Content,
}

impl PageKind {
    fn class(self) -> &'static str {
        match self {
            Self::Title => "textof-title-page",
            Self::Toc => "textof-toc-page",
            Self::Content => "",
        }
    }

    fn numbered(self) -> bool {
        !matches!(self, Self::Title)
    }
}

/// Wraps rendered Markdown in one A4-like page section.
fn render_page_section(content: &str, page_number: usize, kind: PageKind, style: &str) -> String {
    let class = match kind.class() {
        "" => "textof-page".to_owned(),
        extra => format!("textof-page {extra}"),
    };
    let footer = if kind.numbered() {
        format!(
            "<footer class=\"textof-page-number\" aria-label=\"Page {page_number}\">\
             {page_number}</footer>\n"
        )
    } else {
        String::new()
    };

    format!(
        "<section class=\"{class}\" data-page=\"{page_number}\">\n\
         <div class=\"textof-document\" data-style=\"{}\">\n\
         {content}</div>\n\
         {footer}</section>\n",
        escape_html(style)
    )
}

/// CSS appended after the selected style to lay out explicit pages.
const PAGED_CSS: &str = include_str!("../assets/paged.css");

/// Inline script that divides on-screen sheets whose content is taller than
/// one A4 page.
///
/// The script is compiled into the binary (see `assets/paginator.js`) and
/// injected by the renderer rather than read from the installed template, so
/// an old or edited template cannot disable it.
///
/// It moves overflowing page content into additional sheets, renumbers the
/// pages, and repairs the generated table of contents. The split sheets are
/// also what the browser prints, so printed page numbers and the contents stay
/// in agreement. Without JavaScript the sheets simply grow and printing still
/// paginates through the browser's native fragmentation.
const PAGINATOR_JS: &str = include_str!("../assets/paginator.js");

/// Appends [`PAGINATOR_JS`] just before the closing `body` tag.
///
/// Templates are user-editable assets, so a missing or old template must not
/// prevent the paginator from being added. When no `</body>` is present the
/// script is simply appended.
fn inject_paginator(html: &str) -> String {
    let script = format!("<script>\n{PAGINATOR_JS}\n</script>\n");
    let mut output = html.to_owned();

    match output.rfind("</body>") {
        Some(index) => output.insert_str(index, &script),
        None => {
            output.push('\n');
            output.push_str(&script);
        }
    }

    output
}

/// Replaces `{{name}}` placeholders in one pass.
///
/// Values are appended without being scanned again, so a value that happens to
/// contain a placeholder (for example CSS with `{{content}}`) is left alone.
/// Unknown placeholders are preserved verbatim.
fn fill_template(template: &str, values: &[(&str, &str)]) -> String {
    let mut output = String::with_capacity(template.len());
    let mut rest = template;

    while let Some(start) = rest.find("{{") {
        output.push_str(&rest[..start]);
        let after = &rest[start + 2..];

        let Some(end) = after.find("}}") else {
            output.push_str(&rest[start..]);
            return output;
        };

        let key = &after[..end];
        if let Some((_, value)) = values.iter().find(|(name, _)| *name == key) {
            output.push_str(value);
        } else {
            output.push_str("{{");
            output.push_str(key);
            output.push_str("}}");
        }

        rest = &after[end + 2..];
    }

    output.push_str(rest);
    output
}

/// Creates a complete, paginated HTML document from Markdown.
///
/// The leading `---` block becomes the title page. Remaining `---` lines start
/// new content pages. Headings generate a table of contents, and every page
/// after the title page gets a footer number.
///
/// `markdown` is raw Markdown; `lang` sets the `<html lang>` attribute and
/// selects the localized table-of-contents heading.
pub fn gather_into_html(markdown: &str, title: &str, style: &str, lang: &str) -> Result<String> {
    let css = assets::load_style_css(style)?;
    let template = assets::load_template()?;
    let body = build_paginated_body(markdown, style, lang)?;

    let escaped_title = escape_html(title);
    let escaped_style = escape_html(style);
    let escaped_lang = escape_html(lang);
    let css = format!("{css}\n{PAGED_CSS}");

    let html = fill_template(
        &template,
        &[
            ("lang", &escaped_lang),
            ("generator", GENERATOR),
            ("title", &escaped_title),
            ("style_name", &escaped_style),
            ("css", &css),
            ("content", &body.html),
        ],
    );

    Ok(inject_paginator(&html))
}

/// Writes an HTML document to disk, creating parent directories as needed.
pub fn write_html_file(path: &Path, html: &str) -> Result<()> {
    // A bare file name has an empty parent; only create a directory when there
    // is one.
    if let Some(parent) = path.parent()
        && !parent.is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|source| TextofError::io(parent, "create output directory", source))?;
    }

    fs::write(path, html).map_err(|source| TextofError::io(path, "write HTML file", source))
}

/// Converts a Markdown file into a styled HTML file.
///
/// `input` must be a path of a raw markdown file;
/// When `output` is omitted, the input path is reused with an `.html`
/// extension. When `style` is omitted, [`DEFAULT_STYLE`] is used. When `lang`
/// is omitted, [`DEFAULT_LANG`] is used.
pub fn convert_file(
    input: &Path,
    output: Option<&Path>,
    style: Option<&str>,
    lang: Option<&str>,
) -> Result<ConvertResult> {
    let markdown = fs::read_to_string(input)
        .map_err(|source| TextofError::io(input, "read Markdown file", source))?;

    let style = assets::normalize_style_name(style.unwrap_or(DEFAULT_STYLE))?;
    let lang = lang.unwrap_or(DEFAULT_LANG);

    let title = parse_title_page(&markdown, lang)
        .and_then(|page| page.topic)
        .or_else(|| document_title(&markdown))
        .unwrap_or_else(|| {
            input
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("TEXTOF Document")
                .to_owned()
        });

    let html = gather_into_html(&markdown, &title, &style, lang)?;

    let output = output
        .map(Path::to_path_buf)
        .unwrap_or(input.with_extension("html"));

    write_html_file(&output, &html)?;

    Ok(ConvertResult {
        input: input.to_path_buf(),
        output,
        style,
        bytes: html.len() as u64,
    })
}

#[cfg(test)]
#[path = "tests/render.rs"]
mod tests;
