//! A small, dependency-free Markdown syntax highlighter for the editor pane.
//!
//! It covers the constructs people see most often: headings, fences, block
//! quotes, lists, inline code, emphasis, strike-through, and links. This is only
//! a visual aid; no Markdown is parsed into a document model here.
//!
//! Every run uses the same monospaced font and font size, so source lines never
//! jump in height or width while typing.

use std::sync::Arc;

use eframe::egui::{self, Color32, FontId, Galley, Stroke, TextFormat, text::LayoutJob};

use crate::settings::EditorPalette;

/// Font and colors used while laying out Markdown source.
struct Palette {
    font: FontId,
    colors: EditorPalette,
}

impl Palette {
    fn new(font: FontId, colors: EditorPalette) -> Self {
        Self { font, colors }
    }

    /// Base format: the editor font with one color.
    fn simple(&self, color: Color32) -> TextFormat {
        TextFormat::simple(self.font.clone(), color)
    }

    /// Format for ordinary body text.
    fn plain(&self) -> TextFormat {
        self.simple(self.colors.foreground)
    }

    /// Format for a heading. The size deliberately matches body text.
    fn heading(&self) -> TextFormat {
        self.simple(self.colors.heading)
    }

    /// Format for Markdown punctuation such as `#`, `**`, or list bullets.
    fn marker(&self) -> TextFormat {
        self.simple(self.colors.marker)
    }

    /// Format for strong text.
    fn strong(&self) -> TextFormat {
        self.simple(self.colors.strong)
    }

    /// Format for emphasized text.
    fn italic(&self) -> TextFormat {
        TextFormat {
            italics: true,
            ..self.simple(self.colors.foreground)
        }
    }

    /// Format for strike-through text.
    fn struck(&self) -> TextFormat {
        TextFormat {
            strikethrough: Stroke::new(1.0, self.colors.marker),
            ..self.marker()
        }
    }

    /// Format for inline and fenced code.
    fn code(&self) -> TextFormat {
        TextFormat {
            background: self.colors.code_bg,
            expand_bg: 1.5,
            ..self.simple(self.colors.code_fg)
        }
    }

    /// Format for links.
    fn link(&self) -> TextFormat {
        TextFormat {
            underline: Stroke::new(1.0, self.colors.link),
            ..self.simple(self.colors.link)
        }
    }
}

/// A fenced code block, using the same rules as the renderer.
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
    /// no trailing text.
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

/// Lays out Markdown source with syntax colors into an egui [`Galley`].
///
/// Pass this to [`egui::TextEdit::layouter`]:
///
/// ```ignore
/// let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
///     highlight::layout(ui, buf.as_str(), wrap_width, &font_id, colors)
/// };
/// ui.add(egui::TextEdit::multiline(&mut text).layouter(&mut layouter));
/// ```
pub fn layout(
    ui: &egui::Ui,
    text: &str,
    wrap_width: f32,
    font: &FontId,
    colors: EditorPalette,
) -> Arc<Galley> {
    let palette = Palette::new(font.clone(), colors);
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    job.keep_trailing_whitespace = true;

    let mut fence: Option<Fence> = None;

    for line in text.split_inclusive('\n') {
        if let Some(open) = fence {
            append(&mut job, line, palette.code());
            if open.closes(line) {
                fence = None;
            }
            continue;
        }

        if let Some(open) = Fence::open(line) {
            append(&mut job, line, palette.code());
            fence = Some(open);
            continue;
        }

        // Fences and ATX headings allow at most three spaces of indentation;
        // four make an indented code block. Lists may be nested deeper.
        let indent = line.len() - line.trim_start_matches(' ').len();
        let trimmed = &line[indent..];

        if indent <= 3 {
            if let Some(level) = heading_level(trimmed) {
                append(&mut job, &line[..indent], palette.plain());
                append(&mut job, &line[indent..indent + level], palette.marker());
                append(&mut job, &line[indent + level..], palette.heading());
                continue;
            }

            if trimmed.starts_with('>') {
                append(&mut job, line, palette.marker());
                continue;
            }

            if is_thematic_break(trimmed) {
                append(&mut job, line, palette.marker());
                continue;
            }
        }

        if let Some(marker_len) = list_marker_len(trimmed) {
            append(&mut job, &line[..indent], palette.plain());
            append(
                &mut job,
                &line[indent..indent + marker_len],
                palette.marker(),
            );
            append_inline(&mut job, &line[indent + marker_len..], &palette);
            continue;
        }

        append_inline(&mut job, line, &palette);
    }

    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

/// Returns the heading level when a line starts with 1-6 `#` characters.
fn heading_level(trimmed: &str) -> Option<usize> {
    let hashes = trimmed.chars().take_while(|ch| *ch == '#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }

    match trimmed.chars().nth(hashes) {
        None | Some(' ') | Some('\n') | Some('\r') => Some(hashes),
        _ => None,
    }
}

/// Returns `true` for `---`, `***`, or `___` horizontal rules.
fn is_thematic_break(trimmed: &str) -> bool {
    let trimmed = trimmed.trim();
    (trimmed.len() >= 3)
        && (trimmed.chars().all(|ch| ch == '-')
            || trimmed.chars().all(|ch| ch == '*')
            || trimmed.chars().all(|ch| ch == '_'))
}

/// Returns the byte length of a list marker (`- `, `* `, `+ `, `12. `).
fn list_marker_len(trimmed: &str) -> Option<usize> {
    let bytes = trimmed.as_bytes();

    if bytes.len() >= 2 && matches!(bytes[0], b'-' | b'*' | b'+') && bytes[1] == b' ' {
        return Some(2);
    }

    let digits = bytes
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    if digits > 0 && bytes.get(digits) == Some(&b'.') && bytes.get(digits + 1) == Some(&b' ') {
        return Some(digits + 2);
    }

    None
}

/// Appends one run of text with a single format.
fn append(job: &mut LayoutJob, text: &str, format: TextFormat) {
    if !text.is_empty() {
        job.append(text, 0.0, format);
    }
}

/// Finds text wrapped in an opening and closing marker.
///
/// Returns the inner text and the number of bytes consumed, including both
/// markers. `marker` must be a whole number of bytes and non-empty.
fn delimited<'a>(text: &'a str, marker: &str) -> Option<(&'a str, usize)> {
    let after = text.strip_prefix(marker)?;
    let end = after.find(marker)?;
    Some((&after[..end], end + marker.len() * 2))
}

/// Appends a line while highlighting inline constructs.
fn append_inline(job: &mut LayoutJob, text: &str, palette: &Palette) {
    let mut index = 0;

    while index < text.len() {
        let rest = &text[index..];

        // Inline code: `code`.
        if let Some((inner, consumed)) = delimited(rest, "`") {
            append(job, "`", palette.marker());
            append(job, inner, palette.code());
            append(job, "`", palette.marker());
            index += consumed;
            continue;
        }

        // Strong text: **text**.
        if let Some((inner, consumed)) = delimited(rest, "**") {
            append(job, "**", palette.marker());
            append(job, inner, palette.strong());
            append(job, "**", palette.marker());
            index += consumed;
            continue;
        }

        // Strike-through: ~~text~~.
        if let Some((inner, consumed)) = delimited(rest, "~~") {
            append(job, "~~", palette.marker());
            append(job, inner, palette.struck());
            append(job, "~~", palette.marker());
            index += consumed;
            continue;
        }

        // Emphasis: *text* or _text_.
        if let Some(marker) = rest.chars().next().filter(|ch| matches!(ch, '*' | '_')) {
            let marker = &rest[..marker.len_utf8()];
            if let Some((inner, consumed)) = delimited(rest, marker) {
                append(job, marker, palette.marker());
                append(job, inner, palette.italic());
                append(job, marker, palette.marker());
                index += consumed;
                continue;
            }
        }

        // Links: [label](url). A leading `!` for images is consumed as plain
        // text, so the link form is handled on the next scan step.
        if rest.starts_with('[')
            && let Some(close) = rest.find("](")
            && let Some(url_end) = rest[close + 2..].find(')')
        {
            append(job, "[", palette.marker());
            append(job, &rest[1..close], palette.link());
            append(job, "](", palette.marker());
            append(job, &rest[close + 2..close + 2 + url_end], palette.link());
            append(job, ")", palette.marker());
            index += close + url_end + 3;
            continue;
        }

        // Consume plain text up to the next special character.
        let next = rest
            .char_indices()
            .skip(1)
            .find(|(_, ch)| matches!(ch, '`' | '*' | '_' | '~' | '['))
            .map(|(offset, _)| offset)
            .unwrap_or(rest.len());

        append(job, &rest[..next], palette.plain());
        index += next;
    }
}

#[cfg(test)]
#[path = "tests/highlight.rs"]
mod tests;
