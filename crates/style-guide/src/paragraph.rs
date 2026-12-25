//! Optional paragraph formatting for a guide role. Missing fields inherit the
//! receiving document's settings. Zero, where allowed, is an explicit reset.

use serde::{Deserialize, Deserializer, Serialize};

use crate::Error;

// Distinguish omitted properties from an explicit null in an authored guide.
pub(crate) fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Alignment {
    Left,
    Center,
    Right,
    Justify,
    Distribute,
}

/// A multiple of single line spacing, or an absolute line height in points.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "rule", content = "value", deny_unknown_fields)]
pub enum LineSpacing {
    Multiple(f64),
    Exactly(f64),
    AtLeast(f64),
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct Paragraph {
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    pub alignment: Option<Alignment>,
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    pub line_spacing: Option<LineSpacing>,
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    pub space_before_pt: Option<f64>,
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    pub space_after_pt: Option<f64>,
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    pub left_indent_pt: Option<f64>,
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    pub right_indent_pt: Option<f64>,
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    pub first_line_indent_pt: Option<f64>,
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    pub hanging_indent_pt: Option<f64>,
}

impl Paragraph {
    /// Check the same invariants on a manifest and on a deserialized edit plan.
    pub fn validate(&self, role: &str) -> Result<(), Error> {
        let error = |key: &str, reason| Error::Field { field: format!("styles.{role}.paragraph{key}"), reason };
        if self == &Self::default() {
            return Err(error("", "supply at least one paragraph property"));
        }
        if self.first_line_indent_pt.is_some() && self.hanging_indent_pt.is_some() {
            return Err(error("", "choose either firstLineIndentPt or hangingIndentPt"));
        }
        for (key, value, min) in [
            (".spaceBeforePt", self.space_before_pt, 0.0),
            (".spaceAfterPt", self.space_after_pt, 0.0),
            (".leftIndentPt", self.left_indent_pt, -1584.0),
            (".rightIndentPt", self.right_indent_pt, -1584.0),
            (".firstLineIndentPt", self.first_line_indent_pt, 0.0),
            (".hangingIndentPt", self.hanging_indent_pt, 0.0),
        ] {
            if value.is_some_and(|n| !(min..=1584.0).contains(&n)) {
                return Err(error(key, if min.is_sign_negative() { "use -1584 to 1584 pt" } else { "use 0 to 1584 pt" }));
            }
        }
        if let Some(spacing) = self.line_spacing {
            let (range, value, message) = match spacing {
                LineSpacing::Multiple(v) => (0.0625..=132.0, v, "use a multiple from 0.0625 to 132"),
                LineSpacing::Exactly(v) => (0.7..=1584.0, v, "use an exact height from 0.7 to 1584 pt"),
                LineSpacing::AtLeast(v) => (0.05..=1584.0, v, "use a minimum height from 0.05 to 1584 pt"),
            };
            if !range.contains(&value) {
                return Err(error(".lineSpacing.value", message));
            }
        }
        Ok(())
    }
}
