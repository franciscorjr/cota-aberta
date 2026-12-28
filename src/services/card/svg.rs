//! Draws the images as SVG, always in the light theme and with the same colors for everyone.

use std::fmt::Write as _;

use cota_core::card::{Card, Format, SUBJECT, money};

pub const FONT: &str = "Public Sans";
/// The size of the image of the pages without a card.
pub const SITE_SIZE: (u32, u32) = (1200, 630);

const TEXT: &str = "#1C1D21";
const MUTED: &str = "#4A4C54";
const ACCENT: &str = "#5A3558";
const BACKGROUND: &str = "#F2EEF2";
const TRACK: &str = "#D5CAD5";
const LINE: &str = "#CDBFCD";

/// The same drawing of the top of the site, in `Logo.tsx`.
const LOGO: &str = include_str!("../../../resources/logo.svg");

/// The look of a line of text.
#[derive(Clone, Copy, Debug)]
pub struct Style {
    pub size: f32,
    pub weight: u16,
    pub spacing: f32,
    color: &'static str,
}

impl Style {
    const fn new(size: f32, weight: u16, color: &'static str) -> Self {
        Self {
            size,
            weight,
            spacing: 0.0,
            color,
        }
    }

    const fn spaced(self, spacing: f32) -> Self {
        Self { spacing, ..self }
    }
}

/// A piece of text already escaped, whose first words may be bold.
struct Words<'a> {
    bold: &'a str,
    text: &'a str,
}

impl<'a> From<&'a str> for Words<'a> {
    fn from(text: &'a str) -> Self {
        Self { bold: "", text }
    }
}

/// Collects the shapes of an image. `measure` returns how wide a text is.
struct Canvas<'a> {
    size: (u32, u32),
    margin: f32,
    measure: &'a dyn Fn(&str, Style) -> f32,
    shapes: String,
}

impl<'a> Canvas<'a> {
    fn new(size: (u32, u32), margin: f32, measure: &'a dyn Fn(&str, Style) -> f32) -> Self {
        Self {
            size,
            margin,
            measure,
            shapes: String::new(),
        }
    }

    fn width(&self) -> f32 {
        self.size.0 as f32
    }

    /// Writes a line, in smaller letters if it would pass the margin.
    fn text<'t>(&mut self, (x, y): (f32, f32), style: Style, words: impl Into<Words<'t>>) {
        let Words { bold, text } = words.into();
        let width = (self.measure)(bold, Style { weight: 800, ..style }) + (self.measure)(text, style);
        let style = fitting(width, style, self.width() - self.margin - x);
        let spacing = if style.spacing == 0.0 {
            String::new()
        } else {
            format!(r#" letter-spacing="{}""#, style.spacing)
        };
        let bold = if bold.is_empty() {
            String::new()
        } else {
            format!(r#"<tspan font-weight="800">{}</tspan>"#, escape(bold))
        };
        let _ = write!(
            self.shapes,
            r#"<text x="{x}" y="{y}" font-family="{FONT}" font-size="{}" font-weight="{}" fill="{}"{spacing}>{bold}{}</text>"#,
            style.size,
            style.weight,
            style.color,
            escape(text),
        );
    }

    fn rect(&mut self, (x, y): (f32, f32), (width, height): (f32, f32), radius: f32, color: &str) {
        let _ = write!(
            self.shapes,
            r#"<rect x="{x}" y="{y}" width="{width:.1}" height="{height}" rx="{radius}" fill="{color}"/>"#
        );
    }

    fn logo(&mut self, (x, y): (f32, f32), size: f32, color: &str) {
        let place = format!(r#"<svg x="{x}" y="{y}" width="{size}" height="{size}" color="{color}""#);
        self.shapes.push_str(&LOGO.trim_end().replacen("<svg", &place, 1));
    }

    /// A bar from 0% to 100%. The number is the one that shows what is beyond.
    fn bar(&mut self, y: f32, height: f32, radius: f32, share: i64) {
        let full = self.width() - 2.0 * self.margin;
        let used = share.clamp(0, 1000) as f32 / 1000.0 * full;
        self.rect((self.margin, y), (full, height), radius, TRACK);
        if used > 0.0 {
            self.rect((self.margin, y), (used, height), radius.min(used / 2.0), ACCENT);
        }
    }

    /// Writes the name in up to two lines and returns the last baseline.
    fn name(&mut self, name: &str, mut y: f32, leading: f32, one: (Style, f32), two: Style, length: usize) -> f32 {
        let lines = name_lines(name, length);
        let (style, gap) = if lines.len() > 1 { (two, one.1) } else { one };
        let widest = lines.iter().map(|line| (self.measure)(line, style)).fold(0.0, f32::max);
        let fitted = fitting(widest, style, self.width() - 2.0 * self.margin);
        y += style.size + gap;
        for (index, line) in lines.iter().enumerate() {
            if index > 0 {
                y += style.size * leading;
            }
            self.text((self.margin, y), fitted, line.as_str());
        }

        y
    }

    fn finish(self) -> String {
        let (width, height) = self.size;

        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}"><rect width="{width}" height="{height}" fill="{BACKGROUND}"/>{}</svg>"#,
            self.shapes
        )
    }
}

/// The style in which a line of this width fits in the available one.
fn fitting(width: f32, style: Style, available: f32) -> Style {
    if width <= available {
        return style;
    }

    Style {
        size: (style.size * available / width * 10.0).floor() / 10.0,
        ..style
    }
}

/// The image of a deputy in a period.
pub fn card(card: &Card, format: Format, measure: &dyn Fn(&str, Style) -> f32) -> String {
    match format {
        Format::Card => portrait(card, measure),
        Format::Preview => landscape(card, measure),
    }
}

fn portrait(card: &Card, measure: &dyn Fn(&str, Style) -> f32) -> String {
    const X: f32 = 72.0;
    let mut canvas = Canvas::new(Format::Card.size(), X, measure);

    canvas.text((X, 104.0), Style::new(34.0, 700, ACCENT), SUBJECT);
    let last = canvas.name(
        &card.name,
        104.0,
        1.08,
        (Style::new(80.0, 800, TEXT).spaced(-1.5), 16.0),
        Style::new(68.0, 800, TEXT).spaced(-1.5),
        20,
    );
    canvas.text((X, last + 60.0), Style::new(40.0, 600, TEXT), &*card.mandate());

    canvas.text((X, 520.0), Style::new(44.0, 600, TEXT), &*card.opening());
    // Big digits have a wide side bearing...
    canvas.text(
        (X - 6.0, 716.0),
        Style::new(212.0, 800, ACCENT).spaced(-8.0),
        &*card.percentage(),
    );
    canvas.text((X, 798.0), Style::new(44.0, 600, TEXT), &*card.of_quota());
    canvas.bar(832.0, 28.0, 8.0, card.share);
    amounts(&mut canvas, (X, 918.0), 40.0, card);
    canvas.text((X, 970.0), Style::new(34.0, 500, MUTED), &*card.status());

    let (length, size) = if card.is_above_quota() { (63, 30.0) } else { (52, 34.0) };
    let mut y = 1056.0;
    for line in wrap(&card.warning(Format::Card), length) {
        canvas.text((X, y), Style::new(size, 500, TEXT), line.as_str());
        y += size * 1.36;
    }

    canvas.rect((X, 1224.0), (canvas.width() - 2.0 * X, 2.0), 0.0, LINE);
    canvas.text((X, 1270.0), Style::new(30.0, 500, MUTED), &*card.source(Format::Card));
    canvas.text((X, 1312.0), Style::new(32.0, 800, TEXT), &*card.site());

    canvas.finish()
}

fn landscape(card: &Card, measure: &dyn Fn(&str, Style) -> f32) -> String {
    const X: f32 = 60.0;
    /// Where the text next to the percentage starts.
    const SIDE: f32 = 590.0;
    let mut canvas = Canvas::new(Format::Preview.size(), X, measure);

    canvas.text((X, 76.0), Style::new(28.0, 700, ACCENT), SUBJECT);
    let last = canvas.name(
        &card.name,
        76.0,
        1.06,
        (Style::new(60.0, 800, TEXT).spaced(-1.0), 8.0),
        Style::new(50.0, 800, TEXT).spaced(-1.0),
        24,
    );
    canvas.text((X, last + 42.0), Style::new(30.0, 600, TEXT), &*card.mandate());

    canvas.text((X, 286.0), Style::new(30.0, 600, TEXT), &*card.opening());
    let percentage = card.percentage();
    let style = Style::new(140.0, 800, ACCENT).spaced(-5.0);
    let style = fitting(measure(&percentage, style), style, SIDE - 20.0 - X);
    canvas.text((X - 4.0, 410.0), style, &*percentage);
    let of_quota = wrap(&card.of_quota(), 26);
    let mut y = if of_quota.len() > 1 { 326.0 } else { 350.0 };
    for line in of_quota {
        canvas.text((SIDE, y), Style::new(32.0, 600, TEXT), line.as_str());
        y += 38.0;
    }
    amounts(&mut canvas, (SIDE, y + 8.0), 28.0, card);
    canvas.bar(446.0, 18.0, 6.0, card.share);

    canvas.text((X, 508.0), Style::new(27.0, 600, TEXT), &*card.warning(Format::Preview));
    canvas.text(
        (X, 546.0),
        Style::new(24.0, 500, MUTED),
        &*format!("{} {}", card.status(), card.source(Format::Preview)),
    );
    canvas.text((X, 588.0), Style::new(24.0, 800, TEXT), &*card.site());

    canvas.finish()
}

fn amounts(canvas: &mut Canvas<'_>, position: (f32, f32), size: f32, card: &Card) {
    canvas.text(
        position,
        Style::new(size, 500, TEXT),
        Words {
            bold: &money(card.used_cents),
            text: &format!(" de {}", money(card.base_quota_cents)),
        },
    );
}

pub const SITE_LINES: [&str; 3] = ["Veja como cada", "deputado federal usa", "a cota parlamentar"];
pub const SITE_NOTE: &str = "Dados oficiais da Câmara, com a mesma regra para todos.";

/// The image of the pages without a card.
pub fn site(name: &str, host: &str, measure: &dyn Fn(&str, Style) -> f32) -> String {
    const X: f32 = 80.0;
    let mut canvas = Canvas::new(SITE_SIZE, X, measure);

    // The drawing has a small space around it, and what is seen starts at the margin...
    canvas.logo((X - 8.0, 100.0), 72.0, ACCENT);
    canvas.text((X + 72.0, 150.0), Style::new(40.0, 800, ACCENT), name);
    let mut y = 270.0;
    for line in SITE_LINES {
        canvas.text((X - 4.0, y), Style::new(88.0, 800, TEXT).spaced(-3.0), line);
        y += 94.0;
    }
    canvas.text((X, 530.0), Style::new(34.0, 500, MUTED), SITE_NOTE);
    canvas.text((X, 580.0), Style::new(30.0, 700, TEXT), host);

    canvas.finish()
}

/// Everything the image of the site says.
pub fn site_alternative_text(name: &str, host: &str) -> String {
    format!("{name}. {}. {SITE_NOTE} {host}", SITE_LINES.join(" "))
}

/// Splits a name in one or two lines. When two of this length aren't enough, they are as even as possible.
fn name_lines(name: &str, length: usize) -> Vec<String> {
    let lines = wrap(name, length);
    if lines.len() <= 2 {
        return lines;
    }

    let words: Vec<_> = name.split_whitespace().collect();
    (1..words.len())
        .map(|end| vec![words[..end].join(" "), words[end..].join(" ")])
        .min_by_key(|lines| lines.iter().map(|line| line.chars().count()).max())
        .unwrap_or(lines)
}

/// Splits a text in lines of up to this number of characters. A longer word has its own line.
fn wrap(text: &str, length: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split(' ').filter(|word| !word.is_empty()) {
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= length => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_owned()),
        }
    }

    lines
}

/// Makes a text safe inside the SVG, which can't have control characters at all.
pub fn escape(text: &str) -> String {
    text.chars()
        .filter(|letter| !letter.is_control())
        .fold(String::with_capacity(text.len()), |mut escaped, letter| {
            match letter {
                '&' => escaped.push_str("&amp;"),
                '<' => escaped.push_str("&lt;"),
                '>' => escaped.push_str("&gt;"),
                '"' => escaped.push_str("&quot;"),
                '\'' => escaped.push_str("&apos;"),
                _ => escaped.push(letter),
            }
            escaped
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_has_at_most_two_lines_and_every_word() {
        for (name, expected) in [
            ("Marina Exemplo", vec!["Marina Exemplo"]),
            (
                "Maria Philippe de Orleans e Exemplar",
                vec!["Maria Philippe de", "Orleans e Exemplar"],
            ),
            (
                "Missionária Teresa Amostrinha",
                vec!["Missionária Teresa", "Amostrinha"],
            ),
            (
                "Desembargadora Hipotética Constantinopolitana",
                vec!["Desembargadora Hipotética", "Constantinopolitana"],
            ),
        ] {
            assert_eq!(name_lines(name, 20), expected);
        }
    }

    #[test]
    fn outside_text_is_escaped() {
        assert_eq!(
            escape("A&B <\"D'Ávila\">\u{0}\n"),
            "A&amp;B &lt;&quot;D&apos;Ávila&quot;&gt;"
        );
    }

    #[test]
    fn a_wide_line_gets_smaller_letters() {
        let style = Style::new(50.0, 500, TEXT);

        assert_eq!(fitting(500.0, style, 500.0).size, 50.0);
        assert_eq!(fitting(600.0, style, 500.0).size, 41.6);
    }
}
