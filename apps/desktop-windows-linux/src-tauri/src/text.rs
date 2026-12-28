use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Locale {
    En,
    De,
    ZhCn,
}

impl Locale {
    pub const ALL: [Self; 3] = [Self::En, Self::De, Self::ZhCn];

    pub const fn tag(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::De => "de",
            Self::ZhCn => "zh-CN",
        }
    }

    pub fn of(tag: &str) -> Self {
        let tag = tag.to_ascii_lowercase();
        let language = tag.split(['-', '_', '.', '@']).next().unwrap_or_default();
        match language {
            "de" => Self::De,
            "zh" => Self::ZhCn,
            _ => Self::En,
        }
    }

    pub fn system() -> Self {
        sys_locale::get_locale().map_or(Self::En, |tag| Self::of(&tag))
    }

    const fn source(self) -> &'static str {
        match self {
            Self::En => include_str!("../../src/locales/en.json"),
            Self::De => include_str!("../../src/locales/de.json"),
            Self::ZhCn => include_str!("../../src/locales/zh-CN.json"),
        }
    }

    pub fn catalog(self) -> &'static HashMap<String, String> {
        static CATALOGS: OnceLock<HashMap<Locale, HashMap<String, String>>> = OnceLock::new();
        static EMPTY: OnceLock<HashMap<String, String>> = OnceLock::new();
        CATALOGS
            .get_or_init(|| {
                Self::ALL
                    .into_iter()
                    .map(|locale| {
                        (
                            locale,
                            serde_json::from_str(locale.source()).unwrap_or_default(),
                        )
                    })
                    .collect()
            })
            .get(&self)
            .unwrap_or_else(|| EMPTY.get_or_init(HashMap::new))
    }

    // A sentence that Windows says in its own way, such as "this PC", stands beside the other one.
    pub fn text(self, key: &str) -> String {
        let own = cfg!(windows)
            .then(|| self.catalog().get(&format!("{key}.windows")))
            .flatten();
        own.or_else(|| self.catalog().get(key))
            .or_else(|| Self::En.catalog().get(key))
            .cloned()
            .unwrap_or_else(|| key.to_owned())
    }

    pub fn with(self, key: &str, values: &[(&str, &str)]) -> String {
        values.iter().fold(self.text(key), |text, (name, value)| {
            text.replace(&format!("{{{name}}}"), value)
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn placeholders(text: &str) -> BTreeSet<String> {
        text.split('{')
            .skip(1)
            .filter_map(|rest| rest.split_once('}'))
            .map(|(name, _)| name.to_owned())
            .collect()
    }

    #[test]
    fn the_systems_language_chooses_the_catalog() {
        assert_eq!(Locale::of("de_DE.UTF-8"), Locale::De);
        assert_eq!(Locale::of("de-AT"), Locale::De);
        assert_eq!(Locale::of("zh-Hans-CN"), Locale::ZhCn);
        assert_eq!(Locale::of("zh_CN.UTF-8"), Locale::ZhCn);
        assert_eq!(Locale::of("en-GB"), Locale::En);
        assert_eq!(Locale::of("fr-FR"), Locale::En);
        assert_eq!(Locale::of("C"), Locale::En);
    }

    #[test]
    fn every_text_is_in_every_language_with_the_same_placeholders() {
        let english = Locale::En.catalog();
        assert!(!english.is_empty());
        for locale in [Locale::De, Locale::ZhCn] {
            let catalog = locale.catalog();
            assert_eq!(
                catalog.keys().collect::<BTreeSet<_>>(),
                english.keys().collect::<BTreeSet<_>>(),
                "{}",
                locale.tag()
            );
            for (key, text) in catalog {
                assert!(
                    !text.trim().is_empty(),
                    "{key} is empty in {}",
                    locale.tag()
                );
                assert_eq!(
                    placeholders(text),
                    placeholders(english.get(key).unwrap()),
                    "{key} in {}",
                    locale.tag()
                );
            }
        }
    }

    #[test]
    fn german_says_sie_and_no_text_shouts() {
        for (key, text) in Locale::De.catalog() {
            for informal in [" du ", " dein", " dir ", " dich ", "Du ", "Dein"] {
                assert!(!text.contains(informal), "{key} is informal: {text}");
            }
        }
        for locale in Locale::ALL {
            for (key, text) in locale.catalog() {
                assert!(
                    !text.contains('!') && !text.contains('！'),
                    "{key} shouts in {}",
                    locale.tag()
                );
                assert!(
                    !text.contains("..."),
                    "{key} writes three dots instead of an ellipsis in {}",
                    locale.tag()
                );
            }
        }
    }

    #[test]
    fn values_fill_their_placeholders() {
        assert_eq!(
            Locale::En.with("selector.add", &[("address", "kaeso.example.com")]),
            "Add kaeso.example.com"
        );
        assert_eq!(
            Locale::De.with("selector.add", &[("address", "kaeso.example.com")]),
            "kaeso.example.com hinzufügen"
        );
        assert_eq!(
            Locale::ZhCn.with("remove.title", &[("name", "Acme")]),
            "要移除“Acme”吗？"
        );
    }
}
