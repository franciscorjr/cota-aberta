use std::time::Duration;

use app::services::card::image::{ImageError, Images, MAX_DRAWINGS, png, text_width, tree};
use app::services::card::svg;
use cota_core::card::{Card, Format};
use cota_core::period::Date;
use cota_core::timeline::Period;
use laravel::testing::prelude::*;
use resvg::tiny_skia::Pixmap;
use resvg::usvg::{Group, Node};

fn card() -> Card {
    Card {
        name: "Marina Exemplo".into(),
        party: "PEX".into(),
        state: "Goiás".into(),
        of_state: "de Goiás".into(),
        period: Period::Year(2025),
        settled: ((2025, 1), (2025, 12)),
        is_closed: true,
        share: 754,
        used_cents: 37_360_000,
        base_quota_cents: 49_561_032,
        exercise_days: 365,
        verified_on: Date::new(2026, 12, 23),
        site_name: "Linceu Parlamentar".into(),
        host: "exemplo.com.br".into(),
    }
}

/// Longer than anyone in every field.
fn longest() -> Card {
    Card {
        name: "Desembargadora Hipotética Constantinopolitana".into(),
        party: "SOLIDARIEDADE".into(),
        state: "Rio Grande do Norte".into(),
        of_state: "do Rio Grande do Norte".into(),
        period: Period::Legislature(57),
        settled: ((2023, 2), (2026, 8)),
        is_closed: false,
        share: 12_345,
        used_cents: 1_234_567_890,
        base_quota_cents: 1_234_567_890,
        exercise_days: 89,
        host: "um-endereco-provisorio-que-e-muito-longo-mesmo.exemplo.com.br".into(),
        ..card()
    }
}

/// The text and the left and right edges of every line of an image.
fn lines(group: &Group) -> Vec<(String, f32, f32)> {
    group
        .children()
        .iter()
        .flat_map(|node| match node {
            Node::Text(text) => {
                let edges = text.abs_bounding_box();
                let content = text.chunks().iter().map(|chunk| chunk.text()).collect();

                vec![(content, edges.left(), edges.right())]
            }
            Node::Group(group) => lines(group),
            _ => Vec::new(),
        })
        .collect()
}

fn assert_inside(svg: &str, margin: f32) {
    let tree = tree(svg).unwrap();
    for (text, left, right) in lines(tree.root()) {
        // Big letters start a little before the margin, to look aligned with it...
        assert!(
            left >= margin - 7.0 && right <= tree.size().width() - margin + 1.0,
            "{text}: {left} to {right}"
        );
    }
}

#[test]
fn no_text_passes_the_margins() {
    for card in [
        card(),
        longest(),
        Card {
            name: "WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW".into(),
            ..longest()
        },
        Card {
            share: 1001,
            ..longest()
        },
        Card {
            share: 0,
            used_cents: 0,
            ..longest()
        },
    ] {
        assert_inside(&svg::card(&card, Format::Card, &text_width), 72.0);
        assert_inside(&svg::card(&card, Format::Preview, &text_width), 60.0);
    }
    assert_inside(&svg::site("Linceu Parlamentar", &longest().host, &text_width), 80.0);
}

#[test]
fn every_word_of_an_image_is_in_its_alternative_text() {
    for card in [card(), longest()] {
        for format in [Format::Card, Format::Preview] {
            let tree = tree(&svg::card(&card, format, &text_width)).unwrap();
            let alternative = card.alternative_text(format);
            for (line, ..) in lines(tree.root()) {
                assert!(alternative.contains(&line), "{line} isn't in {alternative}");
            }
        }
    }
    let tree = tree(&svg::site("Linceu Parlamentar", "exemplo.com.br", &text_width)).unwrap();
    let alternative = svg::site_alternative_text("Linceu Parlamentar", "exemplo.com.br");
    assert!(lines(tree.root()).iter().all(|(line, ..)| alternative.contains(line)));
}

#[test]
fn a_name_with_symbols_is_drawn_as_it_is() {
    let card = Card {
        name: "Zé & \"D'Ávila\" <b>".into(),
        ..card()
    };
    let tree = tree(&svg::card(&card, Format::Card, &text_width)).unwrap();

    assert_eq!(lines(tree.root())[1].0, card.name);
}

#[test]
fn images_are_png_of_the_right_size() {
    for format in [Format::Card, Format::Preview] {
        let png = png(&svg::card(&longest(), format, &text_width)).unwrap();
        let image = Pixmap::decode_png(&png).unwrap();

        assert_eq!((image.width(), image.height()), format.size());
        assert!(png.len() < 300_000, "{} bytes", png.len());
    }
}

/// The bar is the only shape with the accent color in its middle line.
#[test]
fn the_bar_stops_at_100_and_is_empty_at_zero() {
    let filled = |share| {
        let svg = svg::card(&Card { share, ..card() }, Format::Card, &text_width);
        let image = Pixmap::decode_png(&png(&svg).unwrap()).unwrap();

        (0..image.width())
            .filter(|x| {
                let color = image.pixel(*x, 846).unwrap();
                (color.red(), color.green(), color.blue()) == (0x5a, 0x35, 0x58)
            })
            .count()
    };

    assert_eq!(filled(0), 0);
    assert_eq!(filled(500), 468);
    assert_eq!(filled(1000), 936);
    assert_eq!(filled(1369), 936);
}

#[laravel::test]
async fn only_two_images_are_drawn_at_a_time(app: Application) -> laravel::Result<()> {
    let images = app.resolve::<Images>().await;
    let mut places = Vec::new();
    for _ in 0..MAX_DRAWINGS {
        places.push(images.place().await?);
    }

    let waiting = tokio::time::timeout(Duration::from_millis(50), images.place()).await;
    assert!(waiting.is_err());
    assert!(matches!(images.place().await, Err(ImageError::Busy)));
    drop(places);
    let png = images
        .png(|| svg::site("Linceu Parlamentar", "exemplo.com.br", &text_width))
        .await?;
    assert!(Pixmap::decode_png(&png).is_ok());

    Ok(())
}

/// In the cards the data is what stands out.
#[test]
fn only_the_image_of_the_site_has_the_logo() {
    let drawing = include_str!("../resources/logo.svg");
    let (_, drawing) = drawing.split_once("<path").unwrap();
    let has_logo = |svg: &str| svg.contains(drawing.trim_end());

    let site = svg::site("Linceu Parlamentar", "exemplo.com.br", &text_width);
    assert!(has_logo(&site));
    for format in [Format::Card, Format::Preview] {
        assert!(!has_logo(&svg::card(&card(), format, &text_width)));
    }

    // It has the color of the name next to it, and its place is empty around the drawing.
    let image = Pixmap::decode_png(&png(&site).unwrap()).unwrap();
    let is_accent = |x, y| {
        let color = image.pixel(x, y).unwrap();
        (color.red(), color.green(), color.blue()) == (0x5a, 0x35, 0x58)
    };
    let drawn = (72..144)
        .flat_map(|x| (100..172).map(move |y| (x, y)))
        .filter(|(x, y)| is_accent(*x, *y))
        .count();
    assert!((800..3000).contains(&drawn), "{drawn} pixels");
}
