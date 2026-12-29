#[path = "support/scripts.rs"]
mod scripts;

use scripts::components;

fn component(name: &str) -> String {
    let (_, source) = components().into_iter().find(|(path, _)| path.ends_with(name)).unwrap();

    source
}

#[test]
fn the_keyboard_starts_at_the_link_to_the_content() {
    let layout = component("components/Layout.tsx");
    let skip_link = layout.find("<a href=\"#conteudo\"").unwrap();

    assert!(skip_link < layout.find("<header").unwrap());
    assert!(layout.contains("Pular para o conteúdo"));
    assert!(layout.contains("<main id=\"conteudo\" tabIndex={-1}"));
}

#[test]
fn every_page_has_one_title_for_the_focus() {
    let pages: Vec<_> = components()
        .into_iter()
        .filter(|(path, _)| path.parent().unwrap().ends_with("pages"))
        .collect();

    assert!(!pages.is_empty());
    for (path, source) in pages {
        assert_eq!(source.matches("<h1").count(), 1, "{}", path.display());
        assert!(source.contains("<Layout"), "{}", path.display());
        // Chrome warns about the size of a title in one of these, until the styles load...
        let before = source.split_once("<h1").unwrap().0;
        for element in ["section", "article", "aside", "nav"] {
            assert_eq!(
                before.matches(&format!("<{element}")).count(),
                before.matches(&format!("</{element}>")).count(),
                "{element} of {}",
                path.display()
            );
        }
    }
}

#[test]
fn every_invoice_link_names_its_expense() {
    for (path, source) in components() {
        let is_invoice_link = path.ends_with("components/InvoiceLink.tsx");
        assert_eq!(source.contains("Ver nota<"), is_invoice_link, "{}", path.display());
    }
    assert!(
        component("components/InvoiceLink.tsx").contains("<span className=\"sr-only\"> na Câmara: {expense}</span>")
    );
}

#[test]
fn the_home_page_copies_the_address_with_the_common_button() {
    let home = component("pages/Home.tsx");
    let section = home.find("{mcpAddress && (").unwrap();
    let copy = &home[section..home.find("Por que confiar nos números").unwrap()];

    for part in [
        "<CopyLink",
        "url={mcpAddress}",
        "copiedText=\"Endereço copiado.\"",
        "isMain={false}",
        "isAddressVisible",
        "href=\"/conectar-ia\"",
    ] {
        assert!(copy.contains(part), "{part}");
    }
    assert!(component("components/CopyLink.tsx").contains("{state === 'copied' && copiedText}"));
}

#[test]
fn only_the_theme_button_animates_and_never_with_reduced_motion() {
    let button = component("components/ThemeButton.tsx");
    let flip = &button[button.find("function flip(").unwrap()..];
    let start = flip.find("document.startViewTransition(").unwrap();

    for rule in [
        "save(theme);",
        "!('startViewTransition' in document)",
        "matchMedia('(prefers-reduced-motion: reduce)').matches",
    ] {
        assert!(flip.find(rule).unwrap() < start, "{rule}");
    }
    for (path, source) in components() {
        let is_the_button = path.ends_with("components/ThemeButton.tsx");
        assert_eq!(source.contains("ViewTransition"), is_the_button, "{}", path.display());
    }
}

#[test]
fn the_logo_is_once_in_the_link_to_the_home_page_and_out_of_the_way_of_screen_readers() {
    let layout = component("components/Layout.tsx");
    let link = &layout[layout.find("href=\"/\"").unwrap()..];
    let link = &link[..link.find("</Link>").unwrap()];
    assert!(link.find("<Logo />").unwrap() < link.find("{name}").unwrap());
    let uses: usize = components()
        .iter()
        .map(|(_, source)| source.matches("<Logo").count())
        .sum();
    assert_eq!(uses, 1);

    let logo = component("components/Logo.tsx");
    assert!(logo.contains("aria-hidden=\"true\""));
    // The image of the site draws the file, and the page can only have a copy...
    let file = include_str!("../resources/logo.svg");
    let (_, drawing) = file.split_once(" d=\"").unwrap();
    assert!(logo.contains(drawing.split('"').next().unwrap()));
}
