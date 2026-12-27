use std::sync::atomic::{AtomicUsize, Ordering};

include!(concat!(env!("OUT_DIR"), "/locales.rs"));

// Shared by all windows and native dialogs. This never changes WebView2
// preferences, request headers or the Windows locale.
static CURRENT: AtomicUsize = AtomicUsize::new(0);

pub fn current() -> usize {
    CURRENT.load(Ordering::Relaxed)
}

pub fn select(code: &str) {
    CURRENT.store(
        LANGUAGES.iter().position(|l| l.0 == code).unwrap_or(0),
        Ordering::Relaxed,
    );
}

pub fn tr(key: &'static str) -> &'static str {
    lookup(current(), key).unwrap_or(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_interface_and_fallback() {
        let en = LANGUAGES.iter().position(|l| l.0 == "en-US").unwrap();
        assert_eq!(lookup(en, "mugi界面语言"), Some("Mugi interface language"));
        assert_eq!(lookup(en, "搜索或输入网址"), Some("Search or enter a URL"));
        assert_eq!(lookup(0, "新建标签页"), None);
        assert_eq!(lookup(en, "unknown"), None);
        for (key, _) in crate::SHORTCUTS {
            assert!(lookup(en, key).is_some(), "{key}");
        }
    }

    #[test]
    fn old_preferences_and_language_round_trip() {
        use crate::workspace::Preferences;
        let old = r#"
            onboarding = false
            reduced = true
            start_empty = false
            engine = "Google"
        "#;
        let mut prefs: Preferences = toml::from_str(old).unwrap();
        assert!(prefs.reduced);
        assert!(prefs.ui_language.is_empty());
        prefs.ui_language = "en-US".into();
        let saved = toml::to_string(&prefs).unwrap();
        let loaded: Preferences = toml::from_str(&saved).unwrap();
        assert_eq!(loaded, prefs);
    }
}
