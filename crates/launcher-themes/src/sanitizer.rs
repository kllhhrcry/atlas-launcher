use launcher_domain::SanitizedCss;
use regex::Regex;
use std::sync::OnceLock;

fn import_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?is)@import\b[^;]*(?:;|$)").expect("valid regex"))
}

fn unsafe_url_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"(?is)url\(\s*['"]?\s*(?:https?:|//|javascript:|vbscript:|file:|data:\s*text/html)[^)]*\)"#,
        )
        .expect("valid regex")
    })
}

fn expression_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?is)(?:expression\s*\([^)]*\)|-moz-binding\s*:[^;]*(?:;|$)|behavior\s*:[^;]*(?:;|$))")
            .expect("valid regex")
    })
}

/// Enforces zero-JS, zero-remote-exfiltration rules on user and third-party theme CSS.
///
/// Blocked constructs:
/// - `@import` rules (prevents remote stylesheet loading and tracking pixels)
/// - `url(...)` targeting `http:`, `https:`, protocol-relative `//`, `javascript:`,
///   `vbscript:`, `file:`, or `data:text/html`
/// - legacy CSS script bindings (`expression()`, `-moz-binding`, `behavior`)
///
/// Safe local references (`launcher-asset://...`, relative paths, `data:image/svg+xml`) pass through.
pub fn sanitize_css(raw: &str) -> SanitizedCss {
    let mut warnings = Vec::new();
    let mut out = raw.to_string();

    if import_re().is_match(&out) {
        warnings.push("Blocked @import rule: remote stylesheets are disallowed.".into());
        out = import_re()
            .replace_all(&out, "/* blocked import-rule */")
            .into_owned();
    }

    if unsafe_url_re().is_match(&out) {
        warnings.push(
            "Blocked unsafe url(): only bundled local assets or launcher-asset:// URLs are allowed."
                .into(),
        );
        out = unsafe_url_re().replace_all(&out, "none").into_owned();
    }

    if expression_re().is_match(&out) {
        warnings.push("Blocked legacy CSS script binding (expression/-moz-binding/behavior).".into());
        out = expression_re()
            .replace_all(&out, "/* blocked unsafe css */")
            .into_owned();
    }

    let clean = warnings.is_empty();
    SanitizedCss {
        css: out,
        warnings,
        clean,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_clean_semantic_slot_css() {
        let input = r#"
            [data-slot="game-hero"] { height: 344px; border-radius: 18px; }
            .grain { background-image: url("data:image/svg+xml,%3Csvg/%3E"); }
            .banner { background-image: url("launcher-asset://hero/367520.webp"); }
        "#;
        let res = sanitize_css(input);
        assert!(res.clean);
        assert!(res.warnings.is_empty());
        assert!(res.css.contains("launcher-asset://hero/367520.webp"));
    }

    #[test]
    fn blocks_remote_import_and_external_urls() {
        let input = r#"
            @import url("https://evil.example/leak.css");
            body { background: url('https://tracker.example/pixel.png'); }
            a { background: url(javascript:alert(1)); }
            div { background: url(file:///etc/passwd); }
        "#;
        let res = sanitize_css(input);
        assert!(!res.clean);
        assert_eq!(res.warnings.len(), 2);
        assert!(!res.css.contains("evil.example"));
        assert!(!res.css.contains("tracker.example"));
        assert!(!res.css.contains("javascript:"));
        assert!(!res.css.contains("file:///etc/passwd"));
    }

    #[test]
    fn blocks_css_expressions() {
        let input = "div { width: expression(alert(1)); -moz-binding: url(x); }";
        let res = sanitize_css(input);
        assert!(!res.clean);
        assert!(!res.css.contains("expression("));
        assert!(!res.css.contains("-moz-binding"));
    }
}
