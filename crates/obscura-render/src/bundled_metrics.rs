//! Vertical metrics for the bundled faces.
//!
//! The painted shaper reads ascent, descent and line gap from the embedded
//! font files. The layout-only build has no font parser, so it must use the
//! same numbers and grid-fitting rules from a table. Keeping that table and
//! the family mapping here gives both configurations one owner: the two can
//! no longer disagree about `line-height: normal`, font boxes or
//! `vertical-align: text-top` geometry.

pub(crate) const FAMILY: &str = "Liberation Sans";
pub(crate) const SERIF_FAMILY: &str = "Liberation Serif";
pub(crate) const MONO_FAMILY: &str = "Liberation Mono";
pub(crate) const SYSTEM_FAMILY: &str = "DejaVu Sans";

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FaceMetrics {
    pub ascent: f32,
    pub descent: f32,
    pub line_gap: f32,
    pub units_per_em: f32,
}

/// Horizontal-header metrics for the bundled faces, in font units. The
/// painted path reads the same values from each embedded file; these are the
/// table values for the layout-only build.
pub(crate) fn bundled_face_metrics(family: &str) -> FaceMetrics {
    let (ascent, descent, line_gap) = match family {
        SERIF_FAMILY => (1825.0, 443.0, 87.0),
        MONO_FAMILY => (1705.0, 615.0, 0.0),
        SYSTEM_FAMILY => (1901.0, 483.0, 0.0),
        _ => (1854.0, 434.0, 67.0),
    };
    FaceMetrics {
        ascent,
        descent,
        line_gap,
        units_per_em: 2048.0,
    }
}

/// Resolve `line-height: normal` from the selected face's horizontal header.
///
/// Chromium's FreeType-backed Linux path grid-fits the ascent, descent, and
/// line gap independently before adding them. Multiplying their sum by the
/// font size (or rounding the final line height) is observably different at
/// fractional and small sizes: Liberation Sans at 9.333px is 10px in
/// Chromium, not 11px.
pub(crate) fn normal_line_height(font_size: f32, metrics: FaceMetrics) -> f32 {
    let scale = font_size / metrics.units_per_em.max(1.0);
    (metrics.ascent * scale).round()
        + (metrics.descent * scale).round()
        + (metrics.line_gap * scale).round()
}

/// Grid-fitted font ascent plus descent, excluding both the face line gap and
/// authored CSS `line-height`.
///
/// A non-replaced inline has two different vertical boxes. Its line
/// participation uses the line height, while its painted fragment/client rect
/// uses this raw font box plus block-axis padding and border. Chromium and
/// Gecko both fit ascent and descent independently.
pub(crate) fn fitted_font_box_metrics(font_size: f32, metrics: FaceMetrics) -> (f32, f32) {
    let scale = font_size / metrics.units_per_em.max(1.0);
    (
        (metrics.ascent * scale).round(),
        (metrics.descent * scale).round(),
    )
}

/// Map a CSS `font-family` list to a bundled face the way Chromium resolves the
/// generic families on this host. Chromium's Linux `system-ui` resolves to
/// DejaVu Sans, while `sans-serif`/Arial/Helvetica resolve to Liberation Sans.
/// The first recognizable family wins, matching CSS fallback order.
pub(crate) fn resolve_font_family(fam: Option<&str>) -> &'static str {
    let Some(f) = fam else { return FAMILY };
    for tok in f.split(',') {
        if let Some(family) = bundled_family_for_css_token(tok) {
            return family;
        }
        // Unrecognized named webfont: keep scanning for a generic fallback.
    }
    FAMILY
}

pub(crate) fn bundled_family_for_css_token(token: &str) -> Option<&'static str> {
    let token = token
        .trim()
        .trim_matches(|c| c == '"' || c == '\'')
        .trim()
        .to_ascii_lowercase();
    if token.is_empty() {
        return None;
    }
    if token == "system-ui" || token == "ui-sans-serif" {
        return Some(SYSTEM_FAMILY);
    }
    if token == "monospace"
        || token.contains("mono")
        || token.contains("courier")
        || token.contains("consol")
        || token == "menlo"
        || token == "monaco"
        || token == "code"
    {
        return Some(MONO_FAMILY);
    }
    if token == "serif"
        || token == "georgia"
        || token.contains("times")
        || token == "cambria"
        || token.contains("garamond")
        || token.contains("liberation serif")
        || token == "roman"
    {
        return Some(SERIF_FAMILY);
    }
    if token == "sans-serif"
        || token.contains("sans")
        || token == "arial"
        || token == "helvetica"
        || token == "helvetica neue"
        || token == "-apple-system"
        || token == "roboto"
        || token == "segoe ui"
        || token == "inter"
        || token == "verdana"
        || token == "tahoma"
    {
        return Some(FAMILY);
    }
    None
}

#[cfg(all(test, feature = "paint"))]
mod paint_tests {
    use super::*;

    fn header(bytes: &[u8]) -> FaceMetrics {
        let face = cosmic_text::ttf_parser::Face::parse(bytes, 0).unwrap();
        FaceMetrics {
            ascent: face.ascender().max(0) as f32,
            descent: -(face.descender().min(0) as f32),
            line_gap: face.line_gap().max(0) as f32,
            units_per_em: face.units_per_em() as f32,
        }
    }

    #[test]
    fn table_matches_the_embedded_face_headers() {
        let faces = [
            (FAMILY, include_bytes!("../assets/liberation-sans.ttf") as &[u8]),
            (SERIF_FAMILY, include_bytes!("../assets/liberation-serif.ttf")),
            (MONO_FAMILY, include_bytes!("../assets/liberation-mono.ttf")),
            (SYSTEM_FAMILY, include_bytes!("../assets/dejavu-sans.ttf")),
        ];
        for (family, bytes) in faces {
            assert_eq!(bundled_face_metrics(family), header(bytes), "{family}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_metrics_match_chromium_line_boxes() {
        // Liberation Sans at 16px: 14 + 3 + 1 = 18, not 16 * 1.2.
        assert_eq!(normal_line_height(16.0, bundled_face_metrics(FAMILY)), 18.0);
        // The faces stay distinguishable instead of sharing sans metrics.
        assert_eq!(
            fitted_font_box_metrics(100.0, bundled_face_metrics(FAMILY)),
            (91.0, 21.0)
        );
        assert_eq!(
            fitted_font_box_metrics(100.0, bundled_face_metrics(SERIF_FAMILY)),
            (89.0, 22.0)
        );
    }

    #[test]
    fn family_resolution_prefers_the_first_known_token() {
        assert_eq!(resolve_font_family(Some("'Iowan Old Style', Times, serif")), SERIF_FAMILY);
        assert_eq!(resolve_font_family(Some("Inter, sans-serif")), FAMILY);
        assert_eq!(resolve_font_family(Some("system-ui")), SYSTEM_FAMILY);
        assert_eq!(resolve_font_family(Some("ui-monospace")), MONO_FAMILY);
        assert_eq!(resolve_font_family(Some("Unknown Face")), FAMILY);
    }
}
