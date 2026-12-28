/// Characters a one-line label can't show: control characters, and the format characters
/// that are invisible or reorder text, which can make a name look like another
/// (`Acme\u{202E}gnp.exe` reads as `Acmeexe.png`).
pub fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{061C}'
                | '\u{200B}'..='\u{200F}'
                | '\u{2028}'..='\u{202E}'
                | '\u{2060}'..='\u{2064}'
                | '\u{2066}'..='\u{206F}'
                | '\u{FEFF}'
                | '\u{FFF9}'..='\u{FFFB}'
        )
}

/// Whether nobody sees the character: what [`hidden`] names, and the fillers, variation selectors
/// and tags that take no room or look like a space. They aren't refused where people type a name,
/// since an emoji may bring one along.
fn unseen(c: char) -> bool {
    hidden(c)
        || matches!(
            c,
            '\u{00AD}'
                | '\u{034F}'
                | '\u{115F}'..='\u{1160}'
                | '\u{17B4}'..='\u{17B5}'
                | '\u{180B}'..='\u{180F}'
                | '\u{2065}'
                | '\u{2800}'
                | '\u{3164}'
                | '\u{FE00}'..='\u{FE0F}'
                | '\u{FFA0}'
                | '\u{FFF0}'..='\u{FFF8}'
                | '\u{1BCA0}'..='\u{1BCA3}'
                | '\u{1D173}'..='\u{1D17A}'
                | '\u{E0000}'..='\u{E0FFF}'
        )
}

/// A name a stranger gives itself, such as a client that registers: without what nobody sees, at
/// most `max` characters, and none when nothing is left.
pub fn given_name(name: &str, max: usize) -> Option<String> {
    let seen: String = name.chars().filter(|c| !unseen(*c)).collect();
    let name: String = seen.trim().chars().take(max).collect();
    let name = name.trim_end();
    (!name.is_empty()).then(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::{given_name, hidden};

    #[test]
    fn a_name_a_stranger_gives_itself_keeps_only_what_people_see() {
        for (given, kept) in [
            ("  Claude \u{200B}", Some("Claude")),
            ("Clau\u{200B}de \u{202E}edoC\u{202C}", Some("Claude edoC")),
            ("Cla\u{AD}u\u{FE0F}d\u{E0061}e\u{E0101}", Some("Claude")),
            ("\u{3164}\u{FFA0}\u{2800}\u{115F}", None),
            ("\u{200B}", None),
            ("", None),
            ("数据 助手 \u{1F600}", Some("数据 助手 \u{1F600}")),
        ] {
            assert_eq!(given_name(given, 100).as_deref(), kept, "{given:?}");
        }
        assert_eq!(given_name("abcd ef", 5).as_deref(), Some("abcd"));
    }

    #[test]
    fn invisible_and_reordering_characters_are_hidden() {
        for c in [
            '\0', '\n', '\u{7}', '\u{202E}', '\u{200B}', '\u{2066}', '\u{FEFF}',
        ] {
            assert!(hidden(c), "{c:?}");
        }
        for c in ['a', ' ', '-', 'ü', '数', '\u{1F600}'] {
            assert!(!hidden(c), "{c:?}");
        }
    }
}
