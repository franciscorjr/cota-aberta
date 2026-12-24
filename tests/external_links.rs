#[path = "support/scripts.rs"]
mod scripts;

use scripts::{EXTERNAL_PROPERTIES, components};

/// The opening tags of an element, such as `<a href="#conta">`.
fn tags<'a>(source: &'a str, name: &str) -> Vec<&'a str> {
    source
        .match_indices(&format!("<{name}"))
        .map(|(start, tag)| (&source[start..], tag.len()))
        .filter(|(rest, length)| rest[*length..].starts_with(|next: char| next.is_whitespace()))
        .map(|(rest, _)| &rest[..end_of_tag(rest)])
        .collect()
}

/// A `>` inside of braces, as in an arrow function, doesn't end the tag.
fn end_of_tag(source: &str) -> usize {
    let mut depth = 0;
    for (index, letter) in source.char_indices() {
        match letter {
            '{' => depth += 1,
            '}' => depth -= 1,
            '>' if depth == 0 => return index + 1,
            _ => {}
        }
    }

    source.len()
}

/// An anchor, an e-mail address or a file of the site.
fn stays_in_the_site(tag: &str) -> bool {
    ["href=\"#", "href={`#", "href=\"mailto:", "href={`mailto:", " download="]
        .iter()
        .any(|allowed| tag.contains(allowed))
}

fn problems(source: &str) -> Vec<String> {
    let mut problems: Vec<String> = tags(source, "a")
        .into_iter()
        .filter(|tag| !stays_in_the_site(tag))
        .map(Into::into)
        .collect();
    problems.extend(
        tags(source, "Link")
            .into_iter()
            .filter(|tag| tag.contains("http") || EXTERNAL_PROPERTIES.iter().any(|name| tag.contains(name)))
            .map(Into::into),
    );
    problems.extend(
        ["target=", "window.open("]
            .into_iter()
            .filter(|text| source.contains(text))
            .map(Into::into),
    );

    problems
}

#[test]
fn every_link_to_another_site_is_an_external_link() {
    let mut uses = 0;
    for (path, source) in components() {
        if path.ends_with("components/ExternalLink.tsx") {
            for part in [
                "target=\"_blank\"",
                "rel=\"noopener noreferrer\"",
                "aria-hidden=\"true\"",
                "<span className=\"sr-only\"> (abre em nova guia)</span>",
            ] {
                assert!(source.contains(part), "{part}");
            }
            continue;
        }

        assert_eq!(problems(&source), Vec::<String>::new(), "{}", path.display());
        uses += tags(&source, "ExternalLink").len();
    }

    assert!(uses >= 5);
}

#[test]
fn a_link_out_of_the_component_is_found() {
    for source in [
        "<a href=\"https://exemplo.com.br\">",
        "<a\n    href={props.chamberUrl}\n    onClick={() => close()}\n>",
        "<Link className=\"x\" href={expense.invoiceUrl}>",
        "window.open(url)",
    ] {
        assert_eq!(problems(source).len(), 1, "{source}");
    }
    for source in [
        "<a href=\"#acima-de-100\">",
        "<a href={`mailto:${email}`}>",
        "<a href={card.imageUrl} download={card.fileName}>",
        "<Link href={profileUrl}>",
        "<article>",
    ] {
        assert_eq!(problems(source), Vec::<String>::new());
    }
}
