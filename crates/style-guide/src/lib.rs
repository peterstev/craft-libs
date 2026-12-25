//! A versioned style guide shared by document and presentation editors.
//!
//! The manifest defines named style roles and can include its color and font schemes inline.
//! A guide can also refer to an OOXML theme in a companion OPC package, opened by the caller
//! relative to its authorized guide directory.

mod manifest;
mod paragraph;
pub use paragraph::{Alignment, LineSpacing, Paragraph};
mod theme;

use std::collections::BTreeMap;
use std::io::{self, Read};

use craft_drawingml::color::ColorScheme;
use craft_drawingml::style::ColorRef;
use craft_drawingml::theme::{FontScheme, SysColor};
use serde::Deserialize;

const MAX_MANIFEST_BYTES: u64 = 1 << 20;
const MAX_THEME_BYTES: u64 = 16 << 20;

/// A validated guide. Color references remain linked to the theme.
#[derive(Debug)]
#[non_exhaustive]
pub struct Guide {
    /// The guide's display name.
    pub name: String,
    /// The declared companion filename, when the theme is stored separately.
    pub theme_file: Option<String>,
    /// Color and font schemes.
    pub theme: GuideTheme,
    /// Named roles such as `title`, `body`, and project-specific roles.
    pub styles: BTreeMap<String, Style>,
    /// Informational font acquisition metadata.
    pub font_sources: BTreeMap<ThemeFont, FontSource>,
}

/// The parts of an OOXML theme that a style guide applies.
#[derive(Debug)]
#[non_exhaustive]
pub struct GuideTheme {
    pub name: String,
    pub colors: ColorScheme,
    pub fonts: FontScheme,
    pub sys_colors: Vec<SysColor>,
}

/// A named role, with shared type and color and optional sizes per medium.
#[derive(Debug)]
#[non_exhaustive]
pub struct Style {
    pub font: Option<StyleFont>,
    /// Weight-only character styles can inherit the paragraph typeface.
    pub bold: Option<bool>,
    pub color: Option<ColorRef>,
    /// Whether to restore automatic text color instead of keeping the current one.
    pub automatic_color: bool,
    pub paragraph: Option<Paragraph>,
    pub page: Option<Medium>,
    pub slide: Option<Medium>,
}

/// Size in points for a particular medium.
#[derive(Debug, Deserialize)]
#[non_exhaustive]
#[serde(rename_all = "camelCase")]
pub struct Medium {
    pub size_pt: f64,
}

/// The two native OOXML theme font roles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ThemeFont {
    Major,
    Minor,
}

/// Typeface choice within a style role.
#[derive(Debug, Deserialize)]
#[non_exhaustive]
#[serde(rename_all = "camelCase")]
pub struct StyleFont {
    pub theme_role: ThemeFont,
    #[serde(default = "regular_weight")]
    pub weight: u16,
    /// An exact typeface for a page style using a weight other than regular or bold.
    pub face_name: Option<String>,
}

fn regular_weight() -> u16 {
    400
}

/// Optional metadata for reporting how to obtain or substitute a theme font.
#[derive(Debug, Deserialize)]
#[non_exhaustive]
#[serde(rename_all = "camelCase")]
pub struct FontSource {
    pub publisher_url: Option<String>,
    pub install_notes: Option<String>,
    pub fallback: Option<String>,
}

/// Why a style guide could not be loaded.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[error("cannot read {file}: {source}")]
    Read { file: String, source: io::Error },
    #[error("{file} exceeds the {limit}-byte limit")]
    TooLarge { file: String, limit: u64 },
    #[error("invalid style-guide.json: {0}")]
    Manifest(#[from] serde_json::Error),
    #[error("unsupported style guide schemaVersion {0}; expected 1")]
    Version(u32),
    #[error("{field}: {reason}")]
    Field { field: String, reason: &'static str },
    #[error("invalid theme {file}: {reason}")]
    Theme { file: String, reason: String },
}

/// Load a JSON guide. The opener is used for a companion theme only. It receives a validated
/// single filename and must enforce the guide directory boundary when following links.
/// This function makes no network requests and validates the manifest before asking for a file.
pub fn load<T: Read>(manifest: impl Read, open_theme: impl FnOnce(&str) -> io::Result<T>) -> Result<Guide, Error> {
    let bytes = read_bounded(manifest, "style-guide.json", MAX_MANIFEST_BYTES)?;
    let (manifest, styles) = manifest::parse(&bytes)?;
    let (theme, theme_file) = match manifest.theme {
        manifest::ThemeSource::Companion(file) => {
            let reader = open_theme(&file).map_err(|source| Error::Read { file: file.clone(), source })?;
            let bytes = read_bounded(reader, &file, MAX_THEME_BYTES)?;
            let theme = theme::parse(&bytes).map_err(|reason| Error::Theme { file: file.clone(), reason })?;
            (theme, Some(file))
        }
        manifest::ThemeSource::Inline(inline) => (inline.into_theme(&manifest.name)?, None),
    };
    Ok(Guide { name: manifest.name, theme_file, theme, styles, font_sources: manifest.font_sources })
}

fn read_bounded(reader: impl Read, file: &str, limit: u64) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    reader.take(limit + 1).read_to_end(&mut bytes).map_err(|source| Error::Read { file: file.into(), source })?;
    if bytes.len() as u64 > limit {
        return Err(Error::TooLarge { file: file.into(), limit });
    }
    Ok(bytes)
}
