//! WebAssembly bindings for the xkcd chart playground.
//!
//! The page sends a TOML spec plus the state of its toggle buttons and gets
//! SVG back. The toggles override the matching spec settings; everything
//! else comes from the spec text.

use wasm_bindgen::prelude::*;
use xkcd::spec::{ChartSpec, LegendSpec};

/// State of the playground's toggle buttons.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Toggles {
    pub dark: bool,
    pub legend: bool,
    pub uppercase: bool,
    pub hand_drawn: bool,
    /// 0 keeps the spec's seed.
    pub seed: u32,
}

/// Apply the toggles on top of a parsed spec.
pub fn apply_toggles(spec: &mut ChartSpec, t: Toggles) {
    macro_rules! apply {
        ($s:ident) => {{
            let mut theme = $s.theme.take().unwrap_or_default();
            let preset = theme.preset.take().unwrap_or_default();
            // "classic" is uppercase + opaque fills; keep the fills, the caps
            // button decides the lettering.
            if matches!(preset.as_str(), "classic" | "comic") && theme.fill_opacity.is_none() {
                theme.fill_opacity = Some(1.0);
            }
            theme.preset = Some(if t.dark { "dark" } else { "default" }.to_string());
            theme.uppercase = Some(t.uppercase);
            if !t.hand_drawn {
                theme.wobble = Some(0.0);
                theme.text_wobble = Some(0.0);
            }
            $s.theme = Some(theme);
            $s.legend = Some(match ($s.legend, t.legend) {
                (Some(LegendSpec::At(p)), true) => LegendSpec::At(p),
                (_, on) => LegendSpec::Show(on),
            });
            if t.seed != 0 {
                $s.seed = Some(t.seed as u64);
            }
        }};
    }
    match spec {
        ChartSpec::Bar(s) => apply!(s),
        ChartSpec::Line(s) => apply!(s),
        ChartSpec::Pie(s) => apply!(s),
        ChartSpec::Radar(s) => apply!(s),
    }
}

/// Parse a spec, apply the toggles, and render it.
pub fn render_spec(spec: &str, t: Toggles) -> Result<String, String> {
    let mut parsed = ChartSpec::parse(spec).map_err(|e| e.to_string())?;
    apply_toggles(&mut parsed, t);
    parsed.to_svg(None).map_err(|e| e.to_string())
}

/// Render `spec` (TOML or JSON) to an SVG string. Throws with a readable
/// message if the spec is invalid.
#[wasm_bindgen]
pub fn render(
    spec: &str,
    dark: bool,
    legend: bool,
    uppercase: bool,
    hand_drawn: bool,
    seed: u32,
) -> Result<String, JsError> {
    let t = Toggles {
        dark,
        legend,
        uppercase,
        hand_drawn,
        seed,
    };
    render_spec(spec, t).map_err(|e| JsError::new(&e))
}

/// The commented starter spec for a chart type ("bar", "line", "pie",
/// "radar").
/// The spec as TOML, for saving to a file.
///
/// TOML input is returned unchanged (comments and all). JSON input is
/// converted, keeping its key order. Anything that isn't a valid chart spec
/// is an error, so the saved file always works with `xkcd render`.
pub fn spec_to_toml(spec: &str) -> Result<String, String> {
    ChartSpec::parse(spec).map_err(|e| e.to_string())?;
    if !spec.trim_start().starts_with('{') {
        return Ok(spec.to_string());
    }
    let value: serde_json::Value = serde_json::from_str(spec).map_err(|e| e.to_string())?;
    toml::to_string(&value).map_err(|e| format!("can't write this spec as TOML: {e}"))
}

#[wasm_bindgen]
pub fn to_toml(spec: &str) -> Result<String, JsError> {
    spec_to_toml(spec).map_err(|e| JsError::new(&e))
}

#[wasm_bindgen]
pub fn template(kind: &str) -> Option<String> {
    xkcd::spec::template(kind).map(str::to_string)
}

/// Library version, shown in the page footer.
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ON: Toggles = Toggles {
        dark: false,
        legend: true,
        uppercase: false,
        hand_drawn: true,
        seed: 0,
    };

    #[test]
    fn templates_render_with_every_toggle() {
        for kind in ["bar", "line", "pie", "radar"] {
            let spec = template(kind).unwrap();
            for dark in [false, true] {
                for legend in [false, true] {
                    for uppercase in [false, true] {
                        for hand_drawn in [false, true] {
                            let t = Toggles {
                                dark,
                                legend,
                                uppercase,
                                hand_drawn,
                                seed: 7,
                            };
                            let svg =
                                render_spec(&spec, t).unwrap_or_else(|e| panic!("{kind}: {e}"));
                            assert!(svg.starts_with("<svg"));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn toggles_take_effect() {
        let spec = "type = \"bar\"\ntitle = \"hi\"\nlabels = [\"a\"]\n[[series]]\nvalues = [1]";
        let light = render_spec(spec, ON).unwrap();
        let dark = render_spec(spec, Toggles { dark: true, ..ON }).unwrap();
        assert!(light.contains(r##"fill="#ffffff""##));
        assert!(dark.contains(r##"fill="#1e1e1e""##));
        let caps = render_spec(
            spec,
            Toggles {
                uppercase: true,
                ..ON
            },
        )
        .unwrap();
        assert!(caps.contains(">HI<"));
        // The seed changes the wobble; 0 keeps the spec's.
        assert_ne!(render_spec(spec, Toggles { seed: 1, ..ON }).unwrap(), light);
        assert_eq!(render_spec(spec, Toggles { seed: 0, ..ON }).unwrap(), light);
    }

    #[test]
    fn spec_theme_overrides_survive() {
        let spec = "type = \"bar\"\ntheme = { preset = \"classic\", palette = [\"#123456\"] }\nlabels = [\"a\"]\n[[series]]\nvalues = [1]";
        let svg = render_spec(spec, ON).unwrap();
        assert!(svg.contains("#123456"));
        // classic keeps its opaque fills.
        assert!(!svg.contains(r##"fill="#123456" fill-opacity"##));
    }

    #[test]
    fn errors_are_strings() {
        let e = render_spec("type = \"bar\"\ntitel = 1", ON).unwrap_err();
        assert!(e.contains("titel"));
    }

    #[test]
    fn toml_export() {
        let t = template("pie").unwrap();
        assert_eq!(spec_to_toml(&t).unwrap(), t);
        let json = r#"{"type": "bar", "title": "Hi", "labels": ["a", "b"],
            "series": [{"name": "s", "values": [1, 2]}]}"#;
        let out = spec_to_toml(json).unwrap();
        assert!(out.starts_with("type = \"bar\""), "{out}");
        assert!(ChartSpec::parse(&out).is_ok(), "{out}");
        assert!(spec_to_toml("type = \"nope\"").is_err());
    }
}
