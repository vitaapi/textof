//! Tests for title-page front-matter parsing.

use super::*;

#[test]
fn parses_all_title_page_fields() {
    let markdown = "\
---
author: Ivan Petrov
place: Moscow
conference: RustConf
topic: Markdown to HTML
---

# Introduction
";

    let title_page = parse_title_page(markdown, "en").expect("front matter should be parsed");

    assert_eq!(title_page.author.as_deref(), Some("Ivan Petrov"));
    assert_eq!(title_page.place.as_deref(), Some("Moscow"));
    assert_eq!(title_page.conference.as_deref(), Some("RustConf"));
    assert_eq!(title_page.topic.as_deref(), Some("Markdown to HTML"));
}

#[test]
fn concatenates_repeated_author_lines() {
    let markdown = "\
---
author: Ivan Petrov
author: Anna Petrova
---
";

    let title_page = parse_title_page(markdown, "en").expect("front matter should be parsed");

    assert_eq!(
        title_page.author.as_deref(),
        Some("Ivan Petrov\nAnna Petrova")
    );
}

#[test]
fn ignores_a_leading_byte_order_mark() {
    let markdown = "\u{feff}---\nauthor: Ivan Petrov\n---\n\n# Title\n";

    let title_page =
        parse_title_page(markdown, "en").expect("front matter after a BOM should parse");

    assert_eq!(title_page.author.as_deref(), Some("Ivan Petrov"));
    assert_eq!(
        split_front_matter(markdown).map(|(_, body)| body.trim()),
        Some("# Title")
    );
}

#[test]
fn parses_localized_russian_field_names() {
    let markdown = "\
---
автор: Иван Петров
ученик: Анна Петрова
руководитель: Пётр Сидоров
место: Москва
конференция: RustConf
тема: Markdown в HTML
---
";

    let title_page = parse_title_page(markdown, "ru").expect("front matter should be parsed");

    assert_eq!(title_page.author.as_deref(), Some("Иван Петров"));
    assert_eq!(title_page.student.as_deref(), Some("Анна Петрова"));
    assert_eq!(title_page.supervisor.as_deref(), Some("Пётр Сидоров"));
    assert_eq!(title_page.place.as_deref(), Some("Москва"));
    assert_eq!(title_page.conference.as_deref(), Some("RustConf"));
    assert_eq!(title_page.topic.as_deref(), Some("Markdown в HTML"));
}

#[test]
fn matches_localized_names_using_the_primary_language_subtag() {
    for lang in ["ru", "ru-RU", "ru_RU"] {
        let title_page = parse_title_page("---\nавтор: Иван Петров\n---\n", lang)
            .expect("front matter should be parsed");

        assert_eq!(
            title_page.author.as_deref(),
            Some("Иван Петров"),
            "language {lang}"
        );
    }
}

#[test]
fn accepts_english_keys_for_every_language() {
    for lang in ["en", "ru", "de"] {
        let title_page = parse_title_page("---\nauthor: Ivan Petrov\n---\n", lang)
            .expect("front matter should be parsed");

        assert_eq!(
            title_page.author.as_deref(),
            Some("Ivan Petrov"),
            "language {lang}"
        );
    }
}

#[test]
fn ignores_localized_keys_for_another_language() {
    let title_page =
        parse_title_page("---\nавтор: Иван Петров\n---\n", "en").expect("front matter parses");

    assert_eq!(title_page.author, None);
}

#[test]
fn keeps_the_last_value_for_other_repeated_fields() {
    let markdown = "\
---
place: Moscow
place: Saint Petersburg
topic: First
topic: Second
---
";

    let title_page = parse_title_page(markdown, "en").expect("front matter should be parsed");

    assert_eq!(title_page.place.as_deref(), Some("Saint Petersburg"));
    assert_eq!(title_page.topic.as_deref(), Some("Second"));
}

#[test]
fn accepts_conference_name_alias_and_ignores_unknown_keys() {
    let markdown = "\
---
author: Ivan Petrov
conference name: RustConf 2026
unknown: ignored

topic: A report: with a colon
---
";

    let title_page = parse_title_page(markdown, "en").expect("front matter should be parsed");

    assert_eq!(title_page.author.as_deref(), Some("Ivan Petrov"));
    assert_eq!(title_page.conference.as_deref(), Some("RustConf 2026"));
    assert_eq!(title_page.topic.as_deref(), Some("A report: with a colon"));
    assert_eq!(title_page.place, None);
}

#[test]
fn returns_none_without_complete_front_matter() {
    assert_eq!(parse_title_page("# Heading\n", "en"), None);
    assert_eq!(parse_title_page("---\nauthor: Ivan\n", "en"), None);
    assert_eq!(
        parse_title_page("text\n---\nauthor: Ivan\n---\n", "en"),
        None
    );
}

#[test]
fn splits_front_matter_from_the_body() {
    let markdown = "---\nauthor: Ivan\n---\n\n# Report\n";
    let (front_matter, body) = split_front_matter(markdown).expect("front matter should be split");

    assert_eq!(front_matter, "author: Ivan\n");
    assert_eq!(body, "\n# Report\n");
}

#[test]
fn accepts_trailing_whitespace_on_delimiters() {
    let markdown = "---   \nauthor: Ivan\n--- \n\n# Report\n";
    let (front_matter, body) = split_front_matter(markdown).expect("front matter should be split");

    assert_eq!(front_matter, "author: Ivan\n");
    assert_eq!(body, "\n# Report\n");
}

#[test]
fn detects_an_empty_title_page() {
    assert!(TitlePage::default().is_empty());
    assert!(
        !TitlePage {
            topic: Some("Report".to_owned()),
            ..Default::default()
        }
        .is_empty()
    );
    assert!(
        !TitlePage {
            student: Some("Anna Petrova".to_owned()),
            ..Default::default()
        }
        .is_empty()
    );
    assert!(
        !TitlePage {
            supervisor: Some("Petr Sidorov".to_owned()),
            ..Default::default()
        }
        .is_empty()
    );
}
