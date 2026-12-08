//! Notification privacy policy. Provenance must come from authenticated transfer metadata.
//! Current peers provide none; callers must pass None rather than infer it from MIME.
pub fn preview(enabled: bool, sensitive: Option<bool>, text: Option<&str>) -> Option<String> {
    if !enabled || sensitive != Some(false) {
        return None;
    }
    let text = text?;
    // Bound UTF-8 bytes, strip controls and bidi/format controls, and omit markup delimiters.
    let mut result = String::new();
    for ch in text.chars() {
        if ch.is_control()
            || matches!(ch, '\u{061c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '<' | '>' | '&')
        {
            continue;
        }
        if result.len() + ch.len_utf8() > 160 {
            break;
        }
        result.push(ch);
    }
    (!result.is_empty()).then_some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn privacy_overrides_preferences_and_previews_are_bounded_plain_text() {
        for enabled in [false, true] {
            for provenance in [None, Some(true)] {
                assert!(preview(enabled, provenance, Some("secret")).is_none());
            }
        }
        assert!(preview(false, Some(false), Some("text")).is_none());
        assert_eq!(
            preview(true, Some(false), Some("Text\n<script>&\u{202e}value")),
            Some("Textscriptvalue".into())
        );
        assert_eq!(
            preview(true, Some(false), Some(&"😀".repeat(100)))
                .unwrap()
                .len(),
            160
        );
        assert!(preview(true, Some(false), None).is_none());
    }
}
