#[cfg(not(test))]
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    De,
    Zh,
}

pub const LANG_VAR: &str = "KAESO_LANG";

#[cfg(not(test))]
static LANG: OnceLock<Lang> = OnceLock::new();

#[cfg(test)]
pub fn lang() -> Lang {
    Lang::En
}

#[cfg(not(test))]
pub fn lang() -> Lang {
    *LANG.get_or_init(|| {
        [LANG_VAR, "LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .filter_map(|name| std::env::var(name).ok())
            .find(|value| !value.is_empty())
            .map_or(Lang::En, |value| of_locale(&value))
    })
}

pub fn of_locale(value: &str) -> Lang {
    let tag = value.to_ascii_lowercase();
    let language = tag.split(['_', '-', '.', '@']).next().unwrap_or_default();
    match language {
        "de" => Lang::De,
        "zh" => Lang::Zh,
        _ => Lang::En,
    }
}

#[macro_export]
macro_rules! tr {
    ($en:literal, $de:literal, $zh:literal $(, $($arg:tt)*)?) => {
        match $crate::i18n::lang() {
            $crate::i18n::Lang::En => format!($en $(, $($arg)*)?),
            $crate::i18n::Lang::De => format!($de $(, $($arg)*)?),
            $crate::i18n::Lang::Zh => format!($zh $(, $($arg)*)?),
        }
    };
}
pub use tr;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_locale_names_its_language_before_region_and_encoding() {
        assert_eq!(of_locale("de_DE.UTF-8"), Lang::De);
        assert_eq!(of_locale("de"), Lang::De);
        assert_eq!(of_locale("zh-CN"), Lang::Zh);
        assert_eq!(of_locale("zh_CN.UTF-8"), Lang::Zh);
        assert_eq!(of_locale("en_US.UTF-8"), Lang::En);
        assert_eq!(of_locale("C"), Lang::En);
        assert_eq!(of_locale("fr_FR"), Lang::En);
    }
}
