//! Title-page metadata from the document's leading `---` block.
//!
//! comrak is configured to ignore the first front-matter block, so TEXTOF can
//! read it separately and use it to build a title page later. The block is
//! intentionally parsed as simple `key: value` lines, not full YAML.

/// Front-matter key aliases, grouped as `(language, canonical field, key)`.
///
/// English keys are always accepted as stable field names. The selected
/// document language adds the localized spellings from this table.
const FIELD_NAMES: &[(&str, &str, &str)] = &[
    ("en", "author", "author"),
    ("en", "student", "student"),
    ("en", "supervisor", "supervisor"),
    ("en", "place", "place"),
    ("en", "conference", "conference"),
    ("en", "conference", "conference name"),
    ("en", "conference", "conference_name"),
    ("en", "topic", "topic"),
    ("ru", "author", "автор"),
    ("ru", "student", "ученик"),
    ("ru", "supervisor", "руководитель"),
    ("ru", "place", "место"),
    ("ru", "conference", "конференция"),
    ("ru", "topic", "тема"),
];

/// Metadata shown on a generated title page.
///
/// Every field is optional: a document may provide only some of them, and the
/// renderer can decide which lines to print.
/// Fields `author`, `student`, `supervisor`
/// can be defined several times to add several lines.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TitlePage {
    /// Document author.
    pub author: Option<String>,
    /// Document student.
    /// If there is no author, this field can be used
    /// to define the student who wrote this document.
    pub student: Option<String>,
    /// Document supervisor.
    /// If there is no author, this field can be used
    /// to define the supervisor who supervised this work.
    pub supervisor: Option<String>,
    /// Place where the document was written or presented.
    pub place: Option<String>,
    /// Conference or event name.
    pub conference: Option<String>,
    /// Document topic.
    pub topic: Option<String>,
}

impl TitlePage {
    /// Returns `true` when no known field was provided.
    pub fn is_empty(&self) -> bool {
        self.author.is_none()
            && self.student.is_none()
            && self.supervisor.is_none()
            && self.place.is_none()
            && self.conference.is_none()
            && self.topic.is_none()
    }
}

/// Splits the leading `---` block from the document body.
///
/// The returned slices exclude both delimiter lines. Trailing whitespace on a
/// delimiter line is ignored. Returns [`None`] when the document does not start
/// with a complete front-matter block.
pub(crate) fn split_front_matter(markdown: &str) -> Option<(&str, &str)> {
    // A UTF-8 byte-order mark decodes to U+FEFF and is not document content.
    // Some editors write it at the start of a file; without this strip the
    // first line would be `\u{feff}---` and the title page would be missed.
    let markdown = markdown.strip_prefix('\u{feff}').unwrap_or(markdown);
    let (first_line, rest) = markdown.split_once('\n')?;

    if first_line.trim_end() != "---" {
        return None;
    }

    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        let content = line.strip_suffix('\n').unwrap_or(line);

        if content.trim_end() == "---" {
            let body_start = offset + line.len();
            return Some((&rest[..offset], &rest[body_start..]));
        }

        offset += line.len();
    }

    None
}

/// Appends one line to a field that may occupy several front-matter lines.
fn append_line(field: &mut Option<String>, value: &str) {
    match field {
        Some(existing) => {
            existing.push('\n');
            existing.push_str(value);
        }
        None => *field = Some(value.to_owned()),
    }
}

/// Returns the primary language subtag (`ru-RU` and `ru_RU` both give `ru`).
fn primary_language(lang: &str) -> &str {
    lang.split(['-', '_']).next().unwrap_or(lang)
}

/// Maps a front-matter key to its canonical field name.
///
/// English field names are always accepted. The selected document language
/// adds localized names from [`FIELD_NAMES`].
fn canonical_field(key: &str, lang: &str) -> Option<&'static str> {
    let key = key.trim().to_lowercase();
    let language = primary_language(lang).to_lowercase();

    FIELD_NAMES
        .iter()
        .find(|(code, _, name)| {
            (code.eq_ignore_ascii_case("en") || code.eq_ignore_ascii_case(&language))
                && name.to_lowercase() == key
        })
        .map(|(_, field, _)| *field)
}

/// Parses the first `---` block of a Markdown document.
///
/// The block must start on the first line, exactly like comrak's front-matter
/// delimiter, and must be closed by another `---` line. Lines inside the block
/// use `key: value` syntax.
///
/// The canonical keys are `author`, `student`, `supervisor`, `place`,
/// `conference` (also `conference name` or `conference_name`), and `topic`.
/// English keys are always accepted; `--lang ru` also accepts `автор`,
/// `ученик`, `руководитель`, `место`, `конференция`, and `тема`. Unknown keys
/// and blank lines are ignored.
///
/// A key may be repeated. Repeated `author`, `student`, and `supervisor` lines
/// are joined with a newline so the title page can print several lines; other
/// fields keep the last value.
///
/// Returns [`None`] when the document has no complete leading `---` block.
pub fn parse_title_page(markdown: &str, lang: &str) -> Option<TitlePage> {
    let (front_matter, _) = split_front_matter(markdown)?;
    let mut title_page = TitlePage::default();

    for line in front_matter.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        if value.is_empty() {
            continue;
        }

        match canonical_field(key, lang) {
            Some("author") => append_line(&mut title_page.author, value),
            Some("student") => append_line(&mut title_page.student, value),
            Some("supervisor") => append_line(&mut title_page.supervisor, value),
            Some("place") => title_page.place = Some(value.to_owned()),
            Some("conference") => title_page.conference = Some(value.to_owned()),
            Some("topic") => title_page.topic = Some(value.to_owned()),
            _ => {}
        }
    }

    Some(title_page)
}

#[cfg(test)]
#[path = "tests/title_page.rs"]
mod tests;
