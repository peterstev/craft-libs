use std::collections::BTreeMap;

use craft_drawingml::color::{ColorScheme, ColorTransform, Rgba, SchemeSlot};
use craft_drawingml::style::ColorRef;
use craft_drawingml::theme::{FontScheme, FontSet};
use serde::Deserialize;

use crate::{Error, FontSource, GuideTheme, Medium, Style, StyleFont, ThemeFont};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Version {
    schema_version: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Manifest {
    pub(crate) name: String,
    pub(crate) theme: ThemeSource,
    #[serde(default, deserialize_with = "font_sources")]
    pub(crate) font_sources: BTreeMap<ThemeFont, FontSource>,
    #[serde(deserialize_with = "unique_roles")]
    styles: BTreeMap<String, Role>,
}

fn unique_roles<'de, D: serde::Deserializer<'de>>(input: D) -> Result<BTreeMap<String, Role>, D::Error> {
    struct Roles;
    impl<'de> serde::de::Visitor<'de> for Roles {
        type Value = BTreeMap<String, Role>;

        fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("an object with distinct style roles")
        }

        fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut roles = BTreeMap::new();
            while let Some(name) = map.next_key::<String>()? {
                if roles.contains_key(&name) {
                    return Err(serde::de::Error::custom(format!("duplicate style role {name:?}")));
                }
                roles.insert(name, map.next_value()?);
            }
            Ok(roles)
        }
    }
    input.deserialize_map(Roles)
}

// Optional metadata from future applications may have entirely different shapes.
fn font_sources<'de, D: serde::Deserializer<'de>>(input: D) -> Result<BTreeMap<ThemeFont, FontSource>, D::Error> {
    #[derive(Deserialize)]
    struct Sources {
        major: Option<FontSource>,
        minor: Option<FontSource>,
    }
    let sources = Sources::deserialize(input)?;
    Ok([(ThemeFont::Major, sources.major), (ThemeFont::Minor, sources.minor)]
        .into_iter()
        .filter_map(|(role, source)| source.map(|s| (role, s)))
        .collect())
}

#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum ThemeSource {
    Companion(String),
    Inline(InlineTheme),
}

#[derive(Deserialize)]
pub(crate) struct InlineTheme {
    fonts: InlineFonts,
    colors: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct InlineFonts {
    major: String,
    minor: String,
}

impl InlineTheme {
    pub(crate) fn into_theme(self, name: &str) -> Result<GuideTheme, Error> {
        let font = |role, name: String| {
            if name.trim().is_empty() {
                return Err(field(format!("theme.fonts.{role}"), "give the font family a name"));
            }
            Ok(FontSet { latin: name.trim().into(), ..Default::default() })
        };
        let fonts = FontScheme { name: name.into(), major: font("major", self.fonts.major)?, minor: font("minor", self.fonts.minor)? };
        let mut colors = ColorScheme::new(name, [Rgba::BLACK; 12]);
        for key in self.colors.keys() {
            if !SchemeSlot::from_xml(key).is_some_and(|slot| SchemeSlot::THEME.contains(&slot)) {
                return Err(field(format!("theme.colors.{key}"), "use one of the 12 physical theme slots"));
            }
        }
        for slot in SchemeSlot::THEME {
            let key = slot.xml_name();
            let value = self.colors.get(key).ok_or_else(|| field(format!("theme.colors.{key}"), "supply this palette color"))?;
            let rgb = parse_rgb(value).ok_or_else(|| field(format!("theme.colors.{key}"), "use six hexadecimal RGB digits"))?;
            colors.set(slot, rgb);
        }
        Ok(GuideTheme { name: name.into(), colors, fonts, sys_colors: Vec::new() })
    }
}

fn parse_rgb(value: &str) -> Option<Rgba> {
    let raw = value.trim().strip_prefix('#').unwrap_or(value.trim());
    (raw.len() == 6 && raw.bytes().all(|byte| byte.is_ascii_hexdigit())).then(|| Rgba::from_hex(raw)).flatten()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Role {
    font: Option<StyleFont>,
    bold: Option<bool>,
    color: Option<ThemeColor>,
    #[serde(default)]
    automatic_color: bool,
    #[serde(default, deserialize_with = "crate::paragraph::present")]
    paragraph: Option<crate::Paragraph>,
    page: Option<Medium>,
    slide: Option<Medium>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ThemeColor {
    slot: Option<SchemeSlot>,
    rgb: Option<String>,
    lum_mod: Option<i32>,
    lum_off: Option<i32>,
}

pub(crate) fn parse(bytes: &[u8]) -> Result<(Manifest, BTreeMap<String, Style>), Error> {
    let Version { schema_version } = serde_json::from_slice(bytes)?;
    if schema_version != 1 {
        return Err(Error::Version(schema_version));
    }
    let mut manifest: Manifest = serde_json::from_slice(bytes)?;
    if manifest.name.trim().is_empty() {
        return Err(field("name", "give the guide a name"));
    }
    if let ThemeSource::Companion(name) = &manifest.theme
        && !companion_name(name)
    {
        return Err(field("theme", "use a single .thmx filename in the guide folder"));
    }
    let styles = std::mem::take(&mut manifest.styles)
        .into_iter()
        .map(|(name, role)| {
            let style = role.validate(&name)?;
            Ok((name, style))
        })
        .collect::<Result<_, Error>>()?;
    Ok((manifest, styles))
}

fn companion_name(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(stem, ext)| !stem.trim().is_empty() && ext.eq_ignore_ascii_case("thmx"))
        && !name.contains(['/', '\\', ':'])
        && !name.chars().any(char::is_control)
}

impl Role {
    fn validate(self, name: &str) -> Result<Style, Error> {
        if name.trim().is_empty() {
            return Err(field("styles", "style role names must not be empty"));
        }
        let field = |path, reason| field(format!("styles.{name}.{path}"), reason);
        for (medium, value) in [("page.sizePt", &self.page), ("slide.sizePt", &self.slide)] {
            if value.as_ref().is_some_and(|size| !(size.size_pt as f32).is_finite() || size.size_pt as f32 <= 0.0) {
                return Err(field(medium, "use a positive size in points representable by the renderer"));
            }
        }
        if let Some(font) = &self.font {
            if !(1..=1000).contains(&font.weight) {
                return Err(field("font.weight", "use a font weight from 1 to 1000"));
            }
            if font.face_name.as_ref().is_some_and(|face| face.trim().is_empty())
                || (self.page.is_some() && !matches!(font.weight, 400 | 700) && font.face_name.is_none())
            {
                return Err(field("font.faceName", "supply an exact typeface name for a page weight other than 400 or 700"));
            }
        }
        let color = self.color.map(|color| color.native(name)).transpose()?;
        if self.automatic_color && color.is_some() {
            return Err(field("color", "choose either an explicit color or automatic color"));
        }
        if self.bold.is_some() && self.font.is_some() {
            return Err(field("bold", "use font.weight when specifying a typeface"));
        }
        if let Some(paragraph) = &self.paragraph {
            paragraph.validate(name)?;
        }
        Ok(Style {
            paragraph: self.paragraph,
            font: self.font,
            bold: self.bold,
            color,
            automatic_color: self.automatic_color,
            page: self.page,
            slide: self.slide,
        })
    }
}

impl ThemeColor {
    fn native(self, name: &str) -> Result<ColorRef, Error> {
        if let Some(rgb) = self.rgb {
            if self.slot.is_some() || self.lum_mod.is_some() || self.lum_off.is_some() {
                return Err(field(format!("styles.{name}.color"), "a fixed color cannot include a theme slot or adjustment"));
            }
            return parse_rgb(&rgb).map(ColorRef::rgb).ok_or_else(|| field(format!("styles.{name}.color.rgb"), "use six hexadecimal RGB digits"));
        }
        let Some(slot) = self.slot.filter(|slot| SchemeSlot::THEME.contains(slot)) else {
            return Err(field(format!("styles.{name}.color.slot"), "use one of the 12 physical theme slots"));
        };
        let mut color = ColorRef::scheme(slot);
        for (field_name, transform, value) in
            [("lumMod", ColorTransform::LumMod as fn(i32) -> ColorTransform, self.lum_mod), ("lumOff", ColorTransform::LumOff, self.lum_off)]
        {
            if let Some(value) = value {
                if !(0..=100_000).contains(&value) {
                    return Err(field(format!("styles.{name}.color.{field_name}"), "use an integer from 0 to 100000"));
                }
                color.mods.push(transform(value));
            }
        }
        Ok(color)
    }
}

fn field(field: impl Into<String>, reason: &'static str) -> Error {
    Error::Field { field: field.into(), reason }
}
