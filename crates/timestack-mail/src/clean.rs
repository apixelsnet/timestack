//! Making a message's HTML safe to show: no scripts, forms or frames; links
//! open in the browser. Remote images stay in the HTML; the reader blocks
//! them with a content policy unless the person shows them.
//!
//! Feature doc: docs/features/14-mail-accounts-and-reading.md

use std::collections::HashSet;

/// Safe HTML for the reader.
#[must_use]
pub fn clean(html: &str) -> String {
    let mut b = ammonia::Builder::default();
    b.add_tags(&["style", "center", "font", "table", "thead", "tbody", "tfoot", "tr", "td", "th", "caption", "colgroup", "col"])
        .clean_content_tags(HashSet::from(["script", "noscript", "title"]))
        .add_generic_attributes(&[
            "style",
            "class",
            "align",
            "valign",
            "width",
            "height",
            "bgcolor",
            "color",
            "border",
            "cellpadding",
            "cellspacing",
            "dir",
            "face",
            "size",
        ])
        .add_tag_attributes("img", &["src", "alt", "width", "height"])
        .url_schemes(HashSet::from(["http", "https", "mailto", "cid", "data", "tel"]))
        .link_rel(Some("noopener noreferrer"))
        .set_tag_attribute_value("a", "target", "_blank");
    b.clean(html).to_string()
}

/// Whether the HTML loads images from the internet.
#[must_use]
pub fn has_remote_images(html: &str) -> bool {
    let lower = html.to_lowercase();
    lower.contains("src=\"http")
        || lower.contains("src='http")
        || lower.contains("url(http")
        || lower.contains("background=\"http")
}

/// Text as safe HTML, for messages without an HTML part.
#[must_use]
pub fn text_to_html(text: &str) -> String {
    let esc = text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    format!("<div style=\"white-space:pre-wrap\">{esc}</div>")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_forms_and_handlers_go() {
        let out = clean(
            "<p onclick=\"x()\" style=\"color:red\">Hi <a href=\"https://a.example/\">link</a></p><script>alert(1)</script><form><input></form><iframe src=\"https://x\"></iframe><style>p{margin:0}</style><img src=\"https://t.example/p.gif\">",
        );
        assert!(!out.contains("script") && !out.contains("alert"), "no script: {out}");
        assert!(!out.contains("onclick"), "no handlers");
        assert!(!out.contains("<form") && !out.contains("<iframe"), "no forms or frames");
        assert!(out.contains("target=\"_blank\"") && out.contains("noopener"), "links open outside");
        assert!(out.contains("<style>"), "styles kept");
        assert!(out.contains("style=\"color:red\""), "inline style kept");
        assert!(has_remote_images(&out), "remote image noticed");
        assert_eq!(text_to_html("a < b"), "<div style=\"white-space:pre-wrap\">a &lt; b</div>", "text escaped");
    }
}
