use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[default]
    Russian,
    English,
}

// The UI and image worker share one display language.
static ENGLISH: AtomicBool = AtomicBool::new(false);

impl Language {
    pub fn activate(self) {
        ENGLISH.store(self == Self::English, Ordering::Relaxed);
    }

    pub fn other(self) -> Self {
        match self {
            Self::Russian => Self::English,
            Self::English => Self::Russian,
        }
    }
}

pub fn is_english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

pub fn tr(ru: &'static str, en: &'static str) -> &'static str {
    if is_english() { en } else { ru }
}

#[macro_export]
macro_rules! trf {
    ($ru:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if $crate::language::is_english() {
            format!($en $(, $arg)*)
        } else {
            format!($ru $(, $arg)*)
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Settings;

    #[test]
    fn old_settings_and_language_switching() {
        let mut settings: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.language, Language::Russian);
        settings.language = settings.language.other();
        let data = serde_json::to_string(&settings).unwrap();
        let restored: Settings = serde_json::from_str(&data).unwrap();
        restored.language.activate();
        assert_eq!(tr("Открыть", "Open"), "Open");
        let size = 42;
        assert_eq!(trf!("Размер {size}", "Size {size}"), "Size 42");
        restored.language.other().activate();
        assert_eq!(tr("Открыть", "Open"), "Открыть");
    }
}
