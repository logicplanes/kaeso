use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

// How many items of a kind are named before the rest is only counted.
const NAMED: usize = 3;

// The longest value in bytes. A proxy gives all headers of a reply one buffer, nginx 4 KiB by
// default, and answers 502 for more.
const LONGEST: usize = 1024;

struct Name<'a> {
    name: &'a str,
    // `agent message` for `agent message amsg_1`, `messages[].name` for `messages[4].name`, and
    // the name itself for a setting.
    kind: Cow<'a, str>,
    // An item or a message of the conversation, which grows with every turn.
    in_conversation: bool,
}

// What stands between two commas, and how many names it stands for.
type Entry<'a> = (Cow<'a, str>, usize);

/// The names of what Kaeso left out or adapted, as `kaeso-left-out` and `kaeso-adapted` write them.
///
/// An app sends the whole conversation with every turn, so of its items and messages the first
/// three of a kind are named and the rest is counted: `agent message (9 more)`. What is named twice
/// is written once. A value above 1 KiB names fewer of every kind, tools included, down to counts
/// alone (`agent message (12)`), and what still doesn't fit ends in a count of the rest. The ids are
/// the app's: a comma in one and any character a header can't hold are written as `_`.
pub fn names_in_header(names: &[String]) -> String {
    let mut seen = HashSet::new();
    let names: Vec<Cow<'_, str>> = names
        .iter()
        .filter(|name| seen.insert(name.as_str()))
        .map(|name| writable(name))
        .collect();
    let names: Vec<Name<'_>> = names.iter().map(|name| Name::of(name)).collect();
    let mut totals: HashMap<&str, usize> = HashMap::new();
    for name in &names {
        *totals.entry(name.kind.as_ref()).or_default() += 1;
    }
    let mut entries = written(&names, &totals, NAMED, usize::MAX);
    for named in (0..=NAMED).rev() {
        if length(&entries) <= LONGEST {
            break;
        }
        entries = written(&names, &totals, named, named);
    }
    joined(&entries)
}

fn writable(name: &str) -> Cow<'_, str> {
    let fits = |c: char| matches!(c, ' '..='~') && c != ',';
    if name.chars().all(fits) {
        return name.into();
    }
    let written = |c| if fits(c) { c } else { '_' };
    name.chars().map(written).collect::<String>().into()
}

impl<'a> Name<'a> {
    fn of(name: &'a str) -> Self {
        if let Some((kind, _)) = name.rsplit_once(' ') {
            return Name {
                name,
                kind: kind.strip_suffix(" at").unwrap_or(kind).into(),
                in_conversation: true,
            };
        }
        let mut kind = String::with_capacity(name.len());
        let mut index = false;
        for c in name.chars() {
            index &= c != ']';
            if !index {
                kind.push(c);
            }
            index |= c == '[';
        }
        Name {
            name,
            kind: kind.into(),
            in_conversation: ["messages[", "contents[", "input["]
                .iter()
                .any(|list| name.starts_with(list)),
        }
    }
}

// Names the first `items` of each kind in the conversation and the first `others` of any other.
fn written<'a>(
    names: &'a [Name<'a>],
    totals: &HashMap<&str, usize>,
    items: usize,
    others: usize,
) -> Vec<Entry<'a>> {
    let mut met: HashMap<&str, usize> = HashMap::new();
    let mut entries = Vec::new();
    for name in names {
        let kind = name.kind.as_ref();
        let named = if name.in_conversation { items } else { others };
        let before = met.entry(kind).or_default();
        if *before < named || kind == name.name {
            entries.push((name.name.into(), 1));
        } else if *before == named {
            let rest = totals.get(kind).map_or(1, |total| total - named);
            let more = if named == 0 { "" } else { " more" };
            entries.push((format!("{kind} ({rest}{more})").into(), rest));
        }
        *before += 1;
    }
    entries
}

fn length(entries: &[Entry<'_>]) -> usize {
    let texts: usize = entries.iter().map(|(text, _)| text.len()).sum();
    texts + 2 * entries.len().saturating_sub(1)
}

fn joined(entries: &[Entry<'_>]) -> String {
    let fits = length(entries) <= LONGEST;
    let mut rest: usize = entries.iter().map(|(_, count)| count).sum();
    let mut value = String::new();
    for (text, count) in entries {
        let comma = if value.is_empty() { "" } else { ", " };
        let and_rest = format!(", {rest} more");
        if !fits && value.len() + comma.len() + text.len() + and_rest.len() > LONGEST {
            value.push_str(comma);
            value.push_str(&format!("{rest} more"));
            break;
        }
        value.push_str(comma);
        value.push_str(text);
        rest -= count;
    }
    value
}

#[cfg(test)]
mod tests {
    use super::names_in_header;

    fn header(names: &[&str]) -> String {
        names_in_header(&names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>())
    }

    #[test]
    fn a_few_items_are_all_named() {
        let few = [
            "temperature",
            "agent message amsg_1",
            "tool output call_1",
            "agent message amsg_2",
            "agent message at 7",
            "messages[4].name",
        ];
        assert_eq!(header(&few), few.join(", "));
        assert_eq!(header(&[]), "");
    }

    #[test]
    fn the_first_three_of_a_kind_are_named_and_the_rest_is_counted() {
        assert_eq!(
            header(&[
                "agent message amsg_1",
                "agent message amsg_2",
                "tool output call_1",
                "agent message amsg_3",
                "agent message at 9",
                "temperature",
                "agent message amsg_5",
                "tool output call_2",
            ]),
            "agent message amsg_1, agent message amsg_2, tool output call_1, agent message amsg_3, \
             agent message (2 more), temperature, tool output call_2"
        );
        assert_eq!(
            header(&[
                "messages[1].blocks[0]",
                "messages[1].blocks[2]",
                "messages[3].name",
                "messages[5].blocks[0]",
                "messages[12].blocks[1]",
            ]),
            "messages[1].blocks[0], messages[1].blocks[2], messages[3].name, \
             messages[5].blocks[0], messages[].blocks[] (1 more)"
        );
    }

    #[test]
    fn a_long_conversation_leaves_the_header_short() {
        let names: Vec<String> = (0..5_000)
            .flat_map(|i| {
                [
                    format!("tool call call_{i}"),
                    format!("agent message at {i}"),
                ]
            })
            .collect();
        let header = names_in_header(&names);
        assert!(header.ends_with("tool call (4997 more), agent message (4997 more)"));
        assert!(header.len() < 200, "{header}");
    }

    // The ids are the app's, so no length is certain, and nginx takes 4 KiB for all headers.
    #[test]
    fn a_value_above_a_kibibyte_gives_up_names_for_counts_and_then_ends_in_a_count() {
        let id = "x".repeat(120);
        let mut names = Vec::new();
        for kind in [
            "agent message",
            "tool output",
            "tool call",
            "additional tools",
        ] {
            names.extend((0..10).map(|i| format!("{kind} {id}{i}")));
        }
        names.extend((0..40).map(|i| format!("tools[{i}].tools[{i}]")));
        names.push("temperature".to_owned());
        let one_named = names_in_header(&names);
        assert!(one_named.len() <= 1024, "{one_named}");
        for expected in [
            format!("agent message {id}0, agent message (9 more), tool output {id}0"),
            "additional tools (9 more), tools[0].tools[0], tools[].tools[] (39 more), temperature"
                .to_owned(),
        ] {
            assert!(one_named.contains(&expected), "{one_named}");
        }

        for item in &mut names {
            item.push_str(&"y".repeat(if item.contains(' ') { 200 } else { 0 }));
        }
        assert_eq!(
            names_in_header(&names),
            "agent message (10), tool output (10), tool call (10), additional tools (10), \
             tools[].tools[] (40), temperature"
        );

        let settings: Vec<String> = (0..200).map(|i| format!("a_setting_number_{i}")).collect();
        let cut = names_in_header(&settings);
        assert!(cut.len() <= 1024 && cut.len() > 980, "{}: {cut}", cut.len());
        let (named, rest) = cut.rsplit_once(", ").unwrap();
        let rest: usize = rest.strip_suffix(" more").unwrap().parse().unwrap();
        assert_eq!(named.split(", ").count() + rest, 200, "{cut}");
        assert_eq!(names_in_header(&["z".repeat(2000)]), "1 more");
    }

    // One such id would cost the reply its whole header, and a comma reads as two names.
    #[test]
    fn an_id_no_header_can_hold_is_written_without_what_breaks_it() {
        assert_eq!(
            header(&[
                "tool call call_1\n",
                "tool call ünd,zwei",
                "agent message 消息\u{7f}",
                "temperature",
            ]),
            "tool call call_1_, tool call _nd_zwei, agent message ___, temperature"
        );
    }

    #[test]
    fn tools_and_settings_keep_every_name_and_a_repeated_one_is_written_once() {
        let tools = [
            "tools[0]",
            "tools[1]",
            "tools[2].tools[4]",
            "tools[3]",
            "tools[4]",
        ];
        assert_eq!(header(&tools), tools.join(", "));
        assert_eq!(
            header(&["image_generation_call", "seed", "image_generation_call"]),
            "image_generation_call, seed"
        );
    }
}
