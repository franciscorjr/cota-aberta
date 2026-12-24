//! Turns the drawings into PNG, with the fonts of the executable and never the ones of the system.

use std::sync::{Arc, LazyLock};
use std::time::Duration;

use laravel::container::singleton;
use laravel::task;
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Font, FontData, FontKey, FontResolver, Options, Resolvers, Tree};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::time::timeout;

use super::svg::{FONT, Style};

/// Images drawn at the same time. More of them would leave no processor for the pages.
pub const MAX_DRAWINGS: usize = 2;
/// How long a visitor waits for a place.
pub const MAX_WAIT: Duration = Duration::from_secs(5);

static FONTS: LazyLock<[FontData; 4]> = LazyLock::new(|| {
    [
        &include_bytes!("../../../resources/fonts/PublicSans-Medium.ttf")[..],
        &include_bytes!("../../../resources/fonts/PublicSans-SemiBold.ttf")[..],
        &include_bytes!("../../../resources/fonts/PublicSans-Bold.ttf")[..],
        &include_bytes!("../../../resources/fonts/PublicSans-ExtraBold.ttf")[..],
    ]
    .map(|font| FontData::new(font, 0))
});

#[derive(Debug)]
struct Fonts;

impl FontResolver for Fonts {
    fn select_font(&self, font: &Font) -> Option<FontKey> {
        let key = match font.weight() {
            ..=500 => 0,
            501..=600 => 1,
            601..=700 => 2,
            _ => 3,
        };

        Some(FontKey(key))
    }

    fn select_fallback(&self, _: char, _: &Font, _: &[FontKey]) -> Option<FontKey> {
        None
    }

    fn load(&self, key: FontKey) -> Option<FontData> {
        FONTS.get(key.0 as usize).cloned()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ImageError {
    #[error("too many images are being drawn")]
    Busy,
    #[error("the image could not be drawn: {0}")]
    Drawing(String),
}

/// Draws a few images at a time, outside the threads that answer the requests.
pub struct Images {
    places: Arc<Semaphore>,
}

#[singleton]
async fn images() -> laravel::Result<Images> {
    Ok(Images {
        places: Arc::new(Semaphore::new(MAX_DRAWINGS)),
    })
}

impl Images {
    /// Waits for a place to draw, and fails with [`ImageError::Busy`] when there is none in time.
    pub async fn place(&self) -> Result<OwnedSemaphorePermit, ImageError> {
        timeout(MAX_WAIT, Arc::clone(&self.places).acquire_owned())
            .await
            .ok()
            .and_then(Result::ok)
            .ok_or(ImageError::Busy)
    }

    pub async fn png(&self, draw: impl FnOnce() -> String + Send + 'static) -> laravel::Result<Vec<u8>> {
        let place = self.place().await?;

        // The place goes along, because a drawing goes on even if its visitor leaves...
        Ok(task::spawn_blocking(move || {
            let png = png(&draw());
            drop(place);
            png
        })
        .await??)
    }
}

pub fn png(svg: &str) -> Result<Vec<u8>, ImageError> {
    let tree = tree(svg)?;
    let size = tree.size().to_int_size();
    let mut pixmap = Pixmap::new(size.width(), size.height()).ok_or_else(|| ImageError::Drawing("no size".into()))?;
    resvg::render(&tree, Transform::default(), &mut pixmap.as_mut());

    pixmap
        .encode_png()
        .map_err(|error| ImageError::Drawing(error.to_string()))
}

pub fn tree(svg: &str) -> Result<Tree, ImageError> {
    let resolvers = Resolvers {
        font: &Fonts,
        ..Resolvers::default()
    };

    Tree::from_str(svg, &Options::default(), &resolvers).map_err(|error| ImageError::Drawing(error.to_string()))
}

/// How wide a line is in the image, in pixels.
pub fn text_width(text: &str, style: Style) -> f32 {
    if text.is_empty() {
        return 0.0;
    }

    let Style {
        size, weight, spacing, ..
    } = style;
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"><text xml:space="preserve" font-family="{FONT}" font-size="{size}" font-weight="{weight}" letter-spacing="{spacing}">{}</text></svg>"#,
        super::svg::escape(text)
    );

    // A line that can't be measured counts as one that fits...
    tree(&svg)
        .ok()
        .and_then(|tree| tree.root().bounding_box())
        .map_or(0.0, |edges| edges.width())
}
