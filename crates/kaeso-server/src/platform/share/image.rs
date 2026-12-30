use kaeso_mail::Locale;
use kaeso_store::pg::shared_links::SharedLink;
use rust_decimal::{Decimal, RoundingStrategy};
use time::Date;

use super::data::{SharedData, SharedLimit, SharedPart, SharedRow, SharedSplit};
use super::lettering::Lettering;
use crate::platform::usage_split::{UsageBeforeCounted, UsageSplitPart, UsageSplitSum};

const WIDTH: f32 = 1200.0;
const HEIGHT: f32 = 630.0;
const LEFT: f32 = 80.0;
const RIGHT: f32 = WIDTH - LEFT;
// The light theme of the interface: its paper, inks, lines and the first colour of its charts.
const PAPER: &str = "#ffffff";
const INK: &str = "#0a0a0a";
const QUIET: &str = "#595959";
const LINE: &str = "#e5e5e5";
const BLUE: &str = "#3b82f6";
// The tiles of the page, and the one that grew the most.
const TILE: &str = "#ececec";
const GREW: &str = "#92b8fa";
const WORDMARK: &str = r#"<path d="M0 0H21V44L73.5 0H103L50 45.5L104 100H74.5L34 58.5L21 69.5V100H0V0Z"/>
<path d="M112.5 100 157.5 0H181.5L226.5 100H203.5L194 78H145L135.5 100H112.5ZM152.5 60H186.5L169.5 21L152.5 60Z"/>
<path d="M238.5 0H323.5V19H259.5V40H316.5V58.5H259.5V81H324.5V100H238.5V0Z"/>
<path d="M431.5 2V21C418.5 19.5 402.5 18.5 386.5 18.5C365.5 18.5 361.5 20.5 361.5 29.5C361.5 37 364.5 39 382 39.5L399.5 40C426.5 41 435.5 48 435.5 69.5C435.5 94.5 424 101.5 387.5 101.5C368.5 101.5 352.5 100 340.5 98V79C353.5 80.5 370.5 81.5 387.5 81.5C409.5 81.5 414 80 414 70C414 62 410.5 60 394 59.5L376 59C349 58 339.5 51 339.5 30C339.5 6 352 -1.5 386.5 -1.5C404.5 -1.5 420.5 0 431.5 2Z"/>
<path d="M506.5 -1.5C548.5 -1.5 562.5 11 562.5 50C562.5 89 548.5 101.5 506.5 101.5C464.5 101.5 450.5 89 450.5 50C450.5 11 464.5 -1.5 506.5 -1.5ZM506.5 18.5C478.5 18.5 472.5 24 472.5 50C472.5 76 478.5 81.5 506.5 81.5C534.5 81.5 540.5 76 540.5 50C540.5 24 534.5 18.5 506.5 18.5Z"/>"#;

/// What the picture of a link says: only what its page shows to whoever opens it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Card {
    title: String,
    /// What stands in the title's place when the font can't write it.
    kind: &'static str,
    period: String,
    figure: String,
    unit: String,
    /// How it changed against the period before, where there is one to compare with.
    change: Option<String>,
    course: Course,
}

/// One of the two largest groups of a link's first part, or all others together.
#[derive(Clone, Debug, Default, PartialEq)]
struct Tile {
    name: String,
    value: Decimal,
    figure: String,
    grew: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
enum Course {
    /// The metric of each day of the period.
    Days(Vec<f64>),
    /// Where the metric went.
    Tiles(Vec<Tile>),
    /// How much of a budget is used, from 0 to 1.
    Used(f64),
    #[default]
    None,
}

struct Words {
    usage: &'static str,
    member: &'static str,
    budgets: &'static str,
    summary: &'static str,
    requests: &'static str,
    tokens: &'static str,
    cost: &'static str,
    errors: &'static str,
    tools: &'static str,
    cache: &'static str,
    of: &'static str,
    members: &'static str,
    /// A hidden project, key and member, before its place.
    hidden: [&'static str; 3],
    more: &'static str,
}

const ENGLISH: Words = Words {
    usage: "Usage",
    member: "A member's usage",
    budgets: "Budgets",
    summary: "Project summary",
    requests: "requests",
    tokens: "tokens",
    cost: "spent",
    errors: "of requests failed",
    tools: "tool calls",
    cache: "read from the cache",
    of: "of",
    members: "For members only",
    hidden: ["Project", "Key", "Member"],
    more: "more",
};
const GERMAN: Words = Words {
    usage: "Nutzung",
    member: "Nutzung eines Mitglieds",
    budgets: "Budgets",
    summary: "Projektübersicht",
    requests: "Anfragen",
    tokens: "Token",
    cost: "ausgegeben",
    errors: "der Anfragen fehlgeschlagen",
    tools: "Tool-Aufrufe",
    cache: "aus dem Cache gelesen",
    of: "von",
    members: "Nur für Mitglieder",
    hidden: ["Projekt", "Schlüssel", "Mitglied"],
    more: "weitere",
};

// Inter has no Chinese characters, so a picture for a Chinese reader has English words.
fn words(locale: Locale) -> &'static Words {
    match locale {
        Locale::De => &GERMAN,
        Locale::En | Locale::ZhCn => &ENGLISH,
    }
}

fn written(locale: Option<&str>) -> Locale {
    match locale.and_then(Locale::from_tag) {
        Some(Locale::De) => Locale::De,
        _ => Locale::En,
    }
}

impl Card {
    /// The card of a link's numbers in the language of the person who made it.
    pub(super) fn of(
        link: &SharedLink,
        data: &SharedData,
        window: (Date, Date),
        locale: Option<&str>,
    ) -> Card {
        let locale = written(locale);
        let w = words(locale);
        let (kind, days) = match link.kind.as_str() {
            "member" => (w.member, true),
            "budget" => (w.budgets, false),
            "project_card" => (w.summary, true),
            _ => (w.usage, true),
        };
        let period = if !days {
            locale.date(window.1)
        } else if window.0 == window.1 {
            locale.date(window.0)
        } else {
            locale.range(window.0, window.1)
        };
        let mut change = None;
        let (figure, unit, course) = if days {
            let metric = match link.metric.as_str() {
                "cost" if !data.costs => "requests",
                m => m,
            };
            let (figure, unit) = total(&data.days, metric, &data.currency, locale);
            change = data.splits.first().and_then(|s| changed(s, metric, locale));
            let course = tiles(data, metric, locale).map_or_else(
                || Course::Days(series(&data.days, window, metric)),
                Course::Tiles,
            );
            // Beside a board, a sum of money needs no word after it.
            let is_plain = metric == "cost" && matches!(course, Course::Tiles(_));
            (figure, if is_plain { String::new() } else { unit }, course)
        } else {
            budget(&data.limits, locale).unwrap_or_default()
        };
        Card {
            title: link.title.clone(),
            kind,
            period,
            figure,
            unit,
            change,
            course,
        }
    }
}

/// What a tile is as large as; `None` for a rate and for tool calls, which no tiles add up to.
fn size(sum: &UsageSplitSum, metric: &str) -> Option<Decimal> {
    match metric {
        "cost" => sum.cost.as_deref()?.parse().ok(),
        "tokens" => Some(Decimal::from(
            sum.input_tokens + sum.output_tokens + sum.cache_read_tokens + sum.cache_write_tokens,
        )),
        "requests" => Some(Decimal::from(sum.requests)),
        _ => None,
    }
}

/// The same of a day, or of a row of a breakdown.
fn size_of(r: &SharedRow, metric: &str) -> Decimal {
    match metric {
        "cost" => cost(r),
        "tokens" => Decimal::from(input(r) + r.output_tokens),
        _ => Decimal::from(r.requests),
    }
}

fn growth(part: &UsageSplitPart, metric: &str) -> Option<(Decimal, Decimal)> {
    Some((
        size(part.compared.as_ref()?, metric)?,
        size(part.before.as_ref()?, metric)?,
    ))
}

/// The same words as the page has beside its sum.
fn changed(split: &SharedSplit, metric: &str, locale: Locale) -> Option<String> {
    if split.before_counted != UsageBeforeCounted::Whole {
        return None;
    }
    let (now, before) = growth(&split.total, metric).filter(|(_, b)| *b > Decimal::ZERO)?;
    let day = time::macros::format_description!("[year]-[month]-[day]");
    let first = |s: &str| Date::parse(s, &day).ok();
    let weeks = (first(&split.from)? - first(&split.before_from)?).whole_weeks();
    let de = locale == Locale::De;
    // The same words as on the page (`kaeso.analytics.before` in the console).
    let ago = match (weeks, de) {
        (1, false) => "a week earlier".to_owned(),
        (1, true) => "eine Woche zuvor".to_owned(),
        (52, false) => "a year earlier".to_owned(),
        (52, true) => "ein Jahr zuvor".to_owned(),
        (n, _) => {
            let (en, german) = match n {
                2 => ("two", "zwei"),
                3 => ("three", "drei"),
                4 => ("four", "vier"),
                5 => ("five", "fünf"),
                13 => ("thirteen", "dreizehn"),
                _ => ("", ""),
            };
            match (en, de) {
                ("", false) => format!("{n} weeks earlier"),
                ("", true) => format!("{n} Wochen zuvor"),
                (_, false) => format!("{en} weeks earlier"),
                (_, true) => format!("{german} Wochen zuvor"),
            }
        }
    };
    let percent = ((now / before - Decimal::ONE) * Decimal::ONE_HUNDRED)
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero);
    if percent.is_zero() {
        return Some(if de {
            format!("So viel wie {ago}")
        } else {
            format!("As much as {ago}")
        });
    }
    let share = locale.number(&percent.abs().to_string());
    Some(match (percent > Decimal::ZERO, de) {
        (true, false) => format!("{share}% more than {ago}"),
        (false, false) => format!("{share}% less than {ago}"),
        (true, true) => format!("{share}\u{a0}% mehr als {ago}"),
        (false, true) => format!("{share}\u{a0}% weniger als {ago}"),
    })
}

fn called(by: &str, part: &SharedPart, w: &Words) -> String {
    if let Some(name) = &part.used.name {
        return name.clone();
    }
    if let Some(n) = part.number {
        let [project, key, member] = w.hidden;
        let kind = match by {
            "key" => key,
            "member" => member,
            _ => project,
        };
        return format!("{kind} {n}");
    }
    let key = part.used.key.as_deref().unwrap_or_default();
    match (by, key.split_once('/')) {
        ("model", Some((_, model))) => model.to_owned(),
        _ if key == "playground" => "Playground".to_owned(),
        _ => key.to_owned(),
    }
}

/// The two largest groups and all others together: a picture is seen at a third of its size, where
/// nobody reads more. The last tile is what the others leave of the sum beside them, as both are
/// written, so they add up to it to the cent.
fn tiles(data: &SharedData, metric: &str, locale: Locale) -> Option<Vec<Tile>> {
    let split = data.splits.first()?;
    let w = words(locale);
    let written = |v: Decimal| if metric == "cost" { v.round_dp(2) } else { v };
    let sum = written(data.days.iter().map(|d| size_of(d, metric)).sum());
    // A figure of nothing, also one of less than a cent, has nothing tiles could share.
    if sum <= Decimal::ZERO {
        return None;
    }
    let whole =
        growth(&split.total, metric).filter(|_| split.before_counted == UsageBeforeCounted::Whole);
    let grew = |part: &UsageSplitPart| {
        let (Some((now, before)), Some((all, all_before))) = (growth(part, metric), whole) else {
            return false;
        };
        let pace = all.checked_div(all_before).unwrap_or(Decimal::ONE);
        let (faster, matters) = (Decimal::new(112, 2), Decimal::new(3, 2));
        now > before * pace * faster && now - before * pace > all * matters
    };
    let mut groups = Vec::with_capacity(split.groups.len());
    for g in &split.groups {
        let value = written(size(&g.whole.used.sum, metric)?);
        if value > Decimal::ZERO {
            groups.push(Tile {
                name: called(&split.by, &g.whole, w),
                value,
                figure: String::new(),
                grew: grew(&g.whole.used),
            });
        }
    }
    groups.sort_by_key(|t| std::cmp::Reverse(t.value));
    // The split also counts groups used only in the period before; the breakdown has just this one's.
    let count = data
        .breakdowns
        .iter()
        .find(|b| b.by == split.by)
        .map_or(groups.len(), |b| {
            let is_used = |r: &&SharedRow| size_of(r, metric) > Decimal::ZERO;
            b.rows.iter().filter(is_used).count().max(groups.len())
        });
    let named = if count > 3 { 2 } else { count };
    groups.truncate(named);
    if count > named {
        groups.push(Tile {
            name: format!("{} {}", count - named, w.more),
            ..Tile::default()
        });
    }
    let (last, others) = groups.split_last_mut()?;
    let left = sum - others.iter().map(|t| t.value).sum::<Decimal>();
    if left > Decimal::ZERO {
        last.value = left;
    }
    for t in &mut groups {
        t.figure = match metric {
            "cost" => locale.money(&format!("{:.2}", t.value), &data.currency),
            "tokens" => short(t.value, locale),
            _ => locale.number(&t.value.to_string()),
        };
    }
    Some(groups)
}

/// The budget closest to its end, a project's before a member's or a key's.
fn budget(limits: &[SharedLimit], locale: Locale) -> Option<(String, String, Course)> {
    let read = |l: &SharedLimit| -> Option<(Decimal, Decimal)> {
        let (used, amount) = (
            l.used.as_deref()?.parse().ok()?,
            l.amount.parse::<Decimal>().ok()?,
        );
        (l.kind.ends_with("_budget") && amount > Decimal::ZERO).then_some((used, amount))
    };
    let (l, used, amount) = limits
        .iter()
        // A session's budget has no use of its own to show.
        .filter(|l| l.period != "session")
        .filter_map(|l| read(l).map(|(used, amount)| (l, used, amount)))
        .max_by(|a, b| {
            (a.0.level == "project")
                .cmp(&(b.0.level == "project"))
                .then_with(|| (a.1 / a.2).cmp(&(b.1 / b.2)))
        })?;
    let w = words(locale);
    let write = |v: Decimal| match &l.currency {
        Some(code) => locale.money(&format!("{:.2}", v.round_dp(2)), code),
        None => short(v, locale),
    };
    let unit = match l.kind.as_str() {
        "token_budget" => format!(" {}", w.tokens),
        "request_budget" => format!(" {}", w.requests),
        "tool_call_budget" => format!(" {}", w.tools),
        _ => String::new(),
    };
    let span = window(l, locale);
    let span = if span.is_empty() {
        span
    } else {
        format!(" {span}")
    };
    Some((
        write(used),
        format!("{} {}{unit}{span}", w.of, write(amount)),
        Course::Used(
            (used / amount)
                .to_string()
                .parse::<f64>()
                .unwrap_or(0.0)
                .clamp(0.0, 1.0),
        ),
    ))
}

/// The time a budget counts, as one says it after the amount.
fn window(l: &SharedLimit, locale: Locale) -> String {
    let de = locale == Locale::De;
    if let Some(n) = l.rolling {
        return match (l.period.as_str(), de) {
            ("hour", false) => format!("in the last {n} hours"),
            ("hour", true) => format!("in den letzten {n} Stunden"),
            (_, false) => format!("in the last {n} days"),
            (_, true) => format!("in den letzten {n} Tagen"),
        };
    }
    match (l.period.as_str(), de) {
        ("hour", false) => "this hour",
        ("hour", true) => "diese Stunde",
        ("day", false) => "today",
        ("day", true) => "heute",
        ("week", false) => "this week",
        ("week", true) => "diese Woche",
        ("month", false) => "this month",
        ("month", true) => "diesen Monat",
        _ => "",
    }
    .to_owned()
}

fn sum(days: &[SharedRow], of: impl Fn(&SharedRow) -> u64) -> u64 {
    days.iter().map(of).sum()
}

fn input(r: &SharedRow) -> u64 {
    r.input_tokens + r.cache_read_tokens + r.cache_write_tokens
}

fn cost(r: &SharedRow) -> Decimal {
    r.converted_cost
        .as_deref()
        .and_then(|c| c.parse().ok())
        .unwrap_or_default()
}

/// A period's total of a metric as the page writes it, and the word after it.
fn total(days: &[SharedRow], metric: &str, currency: &str, locale: Locale) -> (String, String) {
    let w = words(locale);
    let share = |part: u64, whole: u64, places: u32| {
        if whole == 0 {
            return "—".to_owned();
        }
        let percent = (Decimal::from(part) * Decimal::ONE_HUNDRED / Decimal::from(whole))
            .round_dp(places)
            .normalize();
        let space = if locale == Locale::De { "\u{a0}" } else { "" };
        format!("{}{space}%", locale.number(&percent.to_string()))
    };
    let requests = sum(days, |r| r.requests);
    let (figure, unit) = match metric {
        "tokens" => (
            short(
                Decimal::from(sum(days, |r| input(r) + r.output_tokens)),
                locale,
            ),
            w.tokens,
        ),
        "cost" => (
            locale.money(
                &format!("{:.2}", days.iter().map(cost).sum::<Decimal>().round_dp(2)),
                currency,
            ),
            w.cost,
        ),
        "errors" => (share(sum(days, |r| r.errors), requests, 1), w.errors),
        "tools" => (
            locale.number(&sum(days, |r| r.tool_calls).to_string()),
            w.tools,
        ),
        "cache" => (
            share(sum(days, |r| r.cache_read_tokens), sum(days, input), 0),
            w.cache,
        ),
        _ => (locale.number(&requests.to_string()), w.requests),
    };
    (figure, unit.to_owned())
}

/// A count in full up to a hundred thousand, then in millions or billions with three or four digits.
fn short(v: Decimal, locale: Locale) -> String {
    let steps = [
        (Decimal::from(1_000_000_000_u64), "B", "\u{a0}Mrd."),
        (Decimal::from(1_000_000_u64), "M", "\u{a0}Mio."),
        (Decimal::from(1_000_u64), "K", "\u{a0}Tsd."),
    ];
    for (step, en, de) in steps {
        if v >= step && v >= Decimal::from(100_000) {
            let n = locale.number(&(v / step).round_dp(1).normalize().to_string());
            return format!("{n}{}", if locale == Locale::De { de } else { en });
        }
    }
    locale.number(&v.round_dp(0).normalize().to_string())
}

/// The metric of each day of the period, days without usage as 0.
fn series(days: &[SharedRow], (from, to): (Date, Date), metric: &str) -> Vec<f64> {
    let mut out = Vec::new();
    let mut day = from;
    while day <= to {
        let key = day.to_string();
        let value = days
            .iter()
            .find(|r| r.key.as_deref() == Some(key.as_str()))
            .map_or(0.0, |r| of(r, metric));
        out.push(value);
        match day.next_day() {
            Some(next) => day = next,
            None => break,
        }
    }
    out
}

#[expect(clippy::cast_precision_loss, reason = "a chart's heights")]
fn of(r: &SharedRow, metric: &str) -> f64 {
    let input = input(r);
    match metric {
        "tokens" => (input + r.output_tokens) as f64,
        "cost" => cost(r).to_string().parse().unwrap_or(0.0),
        "errors" if r.requests > 0 => r.errors as f64 / r.requests as f64,
        "errors" => 0.0,
        "tools" => r.tool_calls as f64,
        "cache" if input > 0 => r.cache_read_tokens as f64 / input as f64,
        "cache" => 0.0,
        _ => r.requests as f64,
    }
}

const TOP: f32 = 372.0;
const FOOT: f32 = 630.0;

/// The days as the interface's charts draw them: a line whose bends never leave the values' range, over a flat tint.
fn curve(values: &[f64]) -> String {
    let highest = values.iter().copied().fold(0.0_f64, f64::max);
    if highest <= 0.0 || values.len() < 2 {
        return format!(
            "<rect y=\"{:.0}\" width=\"{WIDTH}\" height=\"2\" fill=\"{LINE}\"/>",
            FOOT - 90.0
        );
    }
    let floor = FOOT;
    #[expect(clippy::cast_precision_loss, reason = "at most 400 points")]
    let step = WIDTH / (values.len() - 1) as f32;
    let points: Vec<(f32, f32)> = values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            #[expect(
                clippy::cast_precision_loss,
                clippy::cast_possible_truncation,
                reason = "a place in a picture"
            )]
            (
                step * i as f32,
                floor - (v / highest) as f32 * (floor - TOP),
            )
        })
        .collect();
    let slopes: Vec<f32> = points
        .windows(2)
        .map(|p| match p {
            [a, b] => (b.1 - a.1) / (b.0 - a.0),
            _ => 0.0,
        })
        .collect();
    // Fritsch-Carlson's limits keep the line monotone between two days, so it never dips below nothing.
    let tangent = |i: usize| -> f32 {
        let before = i.checked_sub(1).and_then(|b| slopes.get(b)).copied();
        match (before, slopes.get(i).copied()) {
            (Some(a), Some(b)) if a * b > 0.0 => 2.0 * a * b / (a + b),
            (Some(_), Some(_)) => 0.0,
            (Some(only), None) | (None, Some(only)) => only,
            (None, None) => 0.0,
        }
    };
    let mut line = String::new();
    for (i, pair) in points.windows(2).enumerate() {
        let [a, b] = pair else { continue };
        if i == 0 {
            line.push_str(&format!("M{:.1} {:.1}", a.0, a.1));
        }
        let third = (b.0 - a.0) / 3.0;
        line.push_str(&format!(
            "C{:.1} {:.1} {:.1} {:.1} {:.1} {:.1}",
            a.0 + third,
            a.1 + tangent(i) * third,
            b.0 - third,
            b.1 - tangent(i + 1) * third,
            b.0,
            b.1
        ));
    }
    format!(
        "<path d=\"{line}L{WIDTH} {FOOT}L0 {FOOT}Z\" fill=\"{BLUE}\" fill-opacity=\"0.1\"/>\
         <path d=\"{line}\" fill=\"none\" stroke=\"{BLUE}\" stroke-width=\"6\" stroke-linejoin=\"round\"/>"
    )
}

#[expect(clippy::cast_possible_truncation, reason = "a width in a picture")]
fn meter(used: f64) -> String {
    let (y, height) = (470.0_f32, 24.0_f32);
    let width = (RIGHT - LEFT) * used as f32;
    format!(
        "<rect x=\"{LEFT}\" y=\"{y}\" width=\"{}\" height=\"{height}\" rx=\"4\" fill=\"{LINE}\"/>\
         <rect x=\"{LEFT}\" y=\"{y}\" width=\"{width:.1}\" height=\"{height}\" rx=\"4\" fill=\"{BLUE}\"/>",
        RIGHT - LEFT
    )
}

const BOARD: (f32, f32, f32, f32) = (600.0, 64.0, 536.0, 502.0);
const GAP: f32 = 8.0;

/// Where up to three tiles stand: the largest on top, the others beside each other under it, none too
/// small for its two lines.
fn places(values: &[Decimal]) -> Vec<(f32, f32, f32, f32)> {
    let (x, y, w, h) = BOARD;
    let share = |part: Decimal, whole: Decimal, room: f32| {
        let of = part.checked_div(whole).unwrap_or(Decimal::ONE).round_dp(4);
        let of = of.to_string().parse::<f32>().unwrap_or(0.5);
        of.clamp(0.36, 0.68) * (room - GAP)
    };
    match values {
        [] => Vec::new(),
        [_] => vec![BOARD],
        [a, rest @ ..] => {
            let under: Decimal = rest.iter().sum();
            let top = share(*a, a + under, h);
            let low = (y + top + GAP, h - top - GAP);
            let mut out = vec![(x, y, w, top)];
            if let [b, c, ..] = rest {
                let first = share(*b, b + c, w);
                out.push((x, low.0, first, low.1));
                out.push((x + first + GAP, low.0, w - first - GAP, low.1));
            } else {
                out.push((x, low.0, w, low.1));
            }
            out
        }
    }
}

/// The page's own order: what it is, how much, how it changed, and where it went beside it.
fn board(l: &Lettering, card: &Card, title: &str, tiles: &[Tile]) -> String {
    let put = |shapes: &str, x: f32, y: f32, colour: &str| {
        format!("<g transform=\"translate({x:.1} {y:.1})\" fill=\"{colour}\">{shapes}</g>")
    };
    let (left, room) = (64.0, BOARD.0 - 64.0 - 48.0);
    let mut out = String::new();
    let (line, _) = l.fitting(title, &[34.0, 30.0, 26.0], -0.02, room);
    out.push_str(&put(&line.shapes, left, 92.0, INK));
    let (figure, size) = l.fitting(&card.figure, &[104.0, 88.0, 72.0, 60.0], -0.045, room);
    out.push_str(&put(&figure.shapes, left - size * 0.04, 318.0, INK));
    let mut y = 374.0;
    let quiet = match card.unit.as_str() {
        "" => card.period.clone(),
        unit => format!("{unit}, {}", card.period),
    };
    for (text, colour) in card
        .change
        .iter()
        .map(|c| (c.as_str(), INK))
        .chain([(quiet.as_str(), QUIET)])
    {
        let (line, _) = l.fitting(text, &[28.0, 25.0, 22.0], -0.01, room);
        out.push_str(&put(&line.shapes, left, y, colour));
        y += 40.0;
    }
    out.push_str(&wordmark(left, 549.0, 0.17));
    let values: Vec<Decimal> = tiles.iter().map(|t| t.value).collect();
    for (tile, (x, y, w, h)) in tiles.iter().zip(places(&values)) {
        let ground = if tile.grew { GREW } else { TILE };
        out.push_str(&format!(
            "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{w:.1}\" height=\"{h:.1}\" rx=\"14\" fill=\"{ground}\"/>"
        ));
        let mut y = y + 46.0;
        // A name in letters the font doesn't have is left out whole, and its figure stands alone.
        for text in [&tile.name, &tile.figure]
            .into_iter()
            .filter(|t| l.writes(t))
        {
            let (line, _) = l.fitting(text, &[27.0, 24.0, 21.0], -0.01, w - 44.0);
            out.push_str(&put(&line.shapes, x + 22.0, y, INK));
            y += 34.0;
        }
    }
    out
}

fn wordmark(x: f32, y: f32, scale: f32) -> String {
    format!(
        "<g fill=\"{INK}\" transform=\"translate({x:.1} {y:.1}) scale({scale})\">{WORDMARK}</g>"
    )
}

fn svg(card: Option<&Card>, locale: Locale) -> Result<String, String> {
    let l = Lettering::get()?;
    let put = |shapes: &str, x: f32, y: f32, colour: &str| {
        format!("<g transform=\"translate({x:.1} {y:.1})\" fill=\"{colour}\">{shapes}</g>")
    };
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {WIDTH} {HEIGHT}\"><rect width=\"{WIDTH}\" height=\"{HEIGHT}\" fill=\"{PAPER}\"/>"
    );
    let Some(card) = card else {
        let line = l.line(words(locale).members, 44.0, -0.02);
        out.push_str(&wordmark((WIDTH - 562.5 * 0.72) / 2.0, 252.0, 0.72));
        out.push_str(&put(&line.shapes, (WIDTH - line.width) / 2.0, 400.0, QUIET));
        out.push_str("</svg>");
        return Ok(out);
    };
    let mark = 562.5 * 0.26;
    let title = if l.writes(&card.title) {
        card.title.as_str()
    } else {
        card.kind
    };
    if let Course::Tiles(tiles) = &card.course {
        out.push_str(&board(l, card, title, tiles));
        out.push_str("</svg>");
        return Ok(out);
    }
    let (line, _) = l.fitting(
        title,
        &[52.0, 46.0, 40.0],
        -0.025,
        RIGHT - LEFT - mark - 40.0,
    );
    out.push_str(&put(&line.shapes, LEFT, 112.0, INK));
    out.push_str(&put(
        &l.line(&card.period, 34.0, -0.01).shapes,
        LEFT,
        164.0,
        QUIET,
    ));
    out.push_str(&match &card.course {
        Course::Days(values) => curve(values),
        Course::Used(used) => meter(*used),
        Course::Tiles(_) | Course::None => String::new(),
    });
    if !card.figure.is_empty() {
        let (figure, size) = l.fitting(&card.figure, &[136.0, 112.0, 92.0], -0.035, 780.0);
        let y = 326.0;
        out.push_str(&put(&figure.shapes, LEFT - size * 0.03, y, INK));
        let (unit, _) = l.fitting(
            &card.unit,
            &[44.0, 36.0, 30.0],
            -0.02,
            RIGHT - LEFT - figure.width - 24.0,
        );
        out.push_str(&put(&unit.shapes, LEFT + figure.width + 20.0, y, QUIET));
    }
    out.push_str(&wordmark(RIGHT - mark, 84.0, 0.26));
    out.push_str("</svg>");
    Ok(out)
}

/// The picture as a PNG; without a card the one of a link for members, which says no more than that.
pub(super) fn render(card: Option<&Card>, locale: Option<&str>) -> Result<Vec<u8>, String> {
    let tree = resvg::usvg::Tree::from_str(
        &svg(card, written(locale))?,
        &resvg::usvg::Options::default(),
    )
    .map_err(|e| e.to_string())?;
    let size = tree.size().to_int_size();
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size.width(), size.height())
        .ok_or_else(|| "the preview has no size".to_owned())?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::default(),
        &mut pixmap.as_mut(),
    );
    pixmap.encode_png().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use time::macros::date;

    use super::super::data::{SharedBreakdown, SharedGroup};
    use super::*;
    use crate::platform::usage_split::{UsageSplitSteps, UsageStep};

    fn day(key: &str, requests: u64) -> SharedRow {
        SharedRow {
            key: Some(key.into()),
            requests,
            errors: 1,
            input_tokens: 30_000,
            cache_read_tokens: 10_000,
            output_tokens: 5_000,
            converted_cost: Some("1234.5".into()),
            tool_calls: 2,
            ..SharedRow::default()
        }
    }

    fn limit(kind: &str, period: &str, used: &str, amount: &str) -> SharedLimit {
        SharedLimit {
            level: "project".into(),
            name: None,
            number: None,
            kind: kind.into(),
            model: None,
            models: Vec::new(),
            providers: Vec::new(),
            period: period.into(),
            rolling: None,
            measure: "all".into(),
            amount: amount.into(),
            currency: (kind == "spend_budget").then(|| "EUR".into()),
            used: Some(used.into()),
            hard: true,
            resets_at: None,
            window_start: None,
        }
    }

    #[test]
    fn every_day_of_the_period_gets_a_value() {
        let days = [day("2026-11-02", 4), day("2026-11-04", 6)];
        let window = (date!(2026 - 11 - 01), date!(2026 - 11 - 04));
        assert_eq!(series(&days, window, "requests"), [0.0, 4.0, 0.0, 6.0]);
        assert_eq!(
            series(&days, window, "tokens"),
            [0.0, 45_000.0, 0.0, 45_000.0]
        );
        assert_eq!(series(&days, window, "cost"), [0.0, 1234.5, 0.0, 1234.5]);
        assert_eq!(series(&days, window, "cache"), [0.0, 0.25, 0.0, 0.25]);
        assert_eq!(series(&days, window, "errors")[1], 0.25);
        assert_eq!(series(&days, window, "tools")[1], 2.0);
    }

    #[test]
    fn the_main_figure_reads_as_on_the_page_in_both_languages() {
        let days = [day("2026-11-02", 1200), day("2026-11-04", 800)];
        let of = |metric, locale| total(&days, metric, "EUR", locale);
        let en = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        assert_eq!(of("requests", Locale::En), en("2,000", "requests"));
        assert_eq!(of("requests", Locale::De), en("2.000", "Anfragen"));
        assert_eq!(of("tokens", Locale::En), en("90,000", "tokens"));
        assert_eq!(of("cost", Locale::En), en("€2,469.00", "spent"));
        assert_eq!(of("cost", Locale::De), en("2.469,00\u{a0}€", "ausgegeben"));
        assert_eq!(of("errors", Locale::En), en("0.1%", "of requests failed"));
        assert_eq!(of("cache", Locale::De).0, "25\u{a0}%");
        assert_eq!(of("tools", Locale::En), en("4", "tool calls"));
        assert_eq!(total(&[], "errors", "EUR", Locale::En).0, "—");
        assert_eq!(short(Decimal::from(319_800_000), Locale::En), "319.8M");
        assert_eq!(short(Decimal::from(1_500_000), Locale::De), "1,5\u{a0}Mio.");
        assert_eq!(short(Decimal::from(500_000), Locale::En), "500K");
    }

    #[test]
    fn a_projects_budget_leads_and_says_what_time_it_counts() {
        let mut key = limit("spend_budget", "day", "9", "10");
        key.level = "key".into();
        let all = [
            limit("request_rate", "minute", "60", "60"),
            key,
            limit("spend_budget", "month", "53.29", "84.15"),
            limit("token_budget", "week", "10", "100000"),
        ];
        let (figure, unit, course) = budget(&all, Locale::En).unwrap();
        assert_eq!(
            (figure.as_str(), unit.as_str()),
            ("€53.29", "of €84.15 this month")
        );
        assert!(matches!(course, Course::Used(u) if (u - 0.633).abs() < 0.001));
        assert_eq!(
            budget(&all, Locale::De).unwrap().1,
            "von 84,15\u{a0}€ diesen Monat"
        );
        let mut rolling = limit("token_budget", "day", "5", "100000");
        rolling.rolling = Some(7);
        assert_eq!(
            budget(&[rolling], Locale::En).unwrap().1,
            "of 100K tokens in the last 7 days"
        );
        for (period, en, de) in [
            ("hour", "this hour", "diese Stunde"),
            ("day", "today", "heute"),
            ("week", "this week", "diese Woche"),
            ("total", "", ""),
        ] {
            let l = limit("request_budget", period, "1", "2");
            assert_eq!(
                (
                    window(&l, Locale::En).as_str(),
                    window(&l, Locale::De).as_str()
                ),
                (en, de)
            );
        }
        assert!(budget(&[limit("token_rate", "minute", "1", "2")], Locale::En).is_none());
        assert!(budget(&[limit("spend_budget", "session", "1", "2")], Locale::En).is_none());
    }

    #[test]
    fn a_title_the_font_cannot_write_gives_way_to_what_it_is() {
        let card = |title: &str| Card {
            title: title.into(),
            kind: "Usage",
            ..Card::default()
        };
        let drawn = |title: &str| svg(Some(&card(title)), Locale::En).unwrap();
        assert_eq!(drawn("十二月用量"), drawn("Usage"));
        assert_ne!(drawn("December"), drawn("Usage"));
    }

    #[test]
    fn the_curve_stays_between_its_days_and_nothing_draws_a_line() {
        assert!(curve(&[0.0, 0.0]).starts_with("<rect"));
        assert!(curve(&[5.0]).starts_with("<rect"));
        let drawn = curve(&[1.0, 0.0, 0.0, 9.0, 1.0]);
        let lowest = drawn
            .split(['M', 'C', 'L', ' ', 'Z', '"'])
            .filter_map(|n| n.parse::<f32>().ok())
            .fold(0.0_f32, f32::max);
        assert!(lowest <= WIDTH, "{lowest}");
        let line = drawn.split("d=\"").nth(2).unwrap();
        let ys: Vec<f32> = line
            .split('"')
            .next()
            .unwrap()
            .replace(['M', 'C'], " ")
            .split_whitespace()
            .skip(1)
            .step_by(2)
            .map(|n| n.parse().unwrap())
            .collect();
        assert!(ys.iter().all(|y| (TOP..=FOOT).contains(y)), "{ys:?}");
    }

    fn part(name: Option<&str>, number: Option<u32>, now: i64, before: i64) -> SharedPart {
        let sum = |requests| UsageSplitSum {
            requests,
            cost: Some(requests.to_string()),
            ..UsageSplitSum::default()
        };
        SharedPart {
            used: UsageSplitPart {
                key: None,
                name: name.map(Into::into),
                sum: sum(now),
                compared: Some(sum(now)),
                before: Some(sum(before)),
                change: None,
                cost_usd: None,
                unpriced: None,
                media: None,
                answer_time: None,
                steps: UsageSplitSteps::default(),
                steps_before: None,
            },
            number,
            swatch: None,
        }
    }

    fn split(groups: Vec<SharedPart>, total: SharedPart) -> SharedSplit {
        SharedSplit {
            by: "project".into(),
            step: UsageStep::Day,
            time_zone: "UTC".into(),
            time_zone_since: None,
            time_zone_before: None,
            from: "2026-11-29".into(),
            to: "2026-12-28".into(),
            before_from: "2026-10-25".into(),
            before_to: "2026-11-23".into(),
            before_counted: UsageBeforeCounted::Whole,
            counted_since: None,
            compared_until: None,
            currency: "EUR".into(),
            steps: Vec::new(),
            steps_before: Vec::new(),
            first_partial: false,
            last_partial: false,
            total: total.used,
            groups_total: groups.len() as u64,
            groups: groups
                .into_iter()
                .map(|whole| SharedGroup {
                    whole,
                    groups: None,
                    other: None,
                    groups_total: None,
                })
                .collect(),
            other: None,
        }
    }

    fn used(groups: Vec<SharedPart>, total: (i64, i64)) -> SharedData {
        let rows = groups.iter().map(|g| SharedRow {
            requests: g.used.sum.requests.try_into().unwrap(),
            converted_cost: g.used.sum.cost.clone(),
            ..SharedRow::default()
        });
        SharedData {
            breakdowns: vec![SharedBreakdown {
                by: "project".into(),
                rows: rows.collect(),
            }],
            days: vec![SharedRow {
                requests: total.0.try_into().unwrap(),
                converted_cost: Some(total.0.to_string()),
                ..SharedRow::default()
            }],
            splits: vec![split(groups, all_of(total.0, total.1))],
            currency: "EUR".into(),
            costs: true,
            ..SharedData::default()
        }
    }

    #[test]
    fn the_two_largest_stand_beside_all_others_and_the_change_reads_as_on_the_page() {
        let all = used(
            vec![
                part(Some("Checkout"), None, 60, 30),
                part(None, Some(2), 25, 40),
                part(None, Some(3), 10, 10),
                part(Some("Docs"), None, 5, 5),
                part(Some("Ended"), None, 0, 9),
            ],
            (100, 85),
        );
        let drawn = tiles(&all, "cost", Locale::De).unwrap();
        let said: Vec<_> = drawn
            .iter()
            .map(|t| (t.name.as_str(), t.figure.as_str(), t.grew))
            .collect();
        assert_eq!(
            said,
            [
                ("Checkout", "60,00\u{a0}€", true),
                ("Projekt 2", "25,00\u{a0}€", false),
                ("2 weitere", "15,00\u{a0}€", false),
            ],
            "all others by their number, without one used only before"
        );
        let split = &all.splits[0];
        assert_eq!(
            changed(split, "cost", Locale::En).unwrap(),
            "18% more than five weeks earlier"
        );
        assert_eq!(
            changed(split, "requests", Locale::De).unwrap(),
            "18\u{a0}% mehr als fünf Wochen zuvor"
        );
        let mut unknown = split.clone();
        unknown.before_counted = UsageBeforeCounted::Part;
        assert_eq!(changed(&unknown, "cost", Locale::En), None);
        let nothing = used(vec![part(Some("Checkout"), None, 0, 9)], (0, 9));
        assert!(tiles(&nothing, "requests", Locale::En).is_none());
    }

    #[test]
    fn a_figure_of_nothing_draws_no_tiles_whatever_the_requests() {
        // Free or without a price, and so little that the figure reads $0.00.
        for cost in ["0", "0.0004"] {
            let mut free = priced();
            for g in &mut free.splits[0].groups {
                g.whole.used.sum.cost = Some(cost.into());
            }
            free.splits[0].total.sum.cost = Some(cost.into());
            for r in free.days.iter_mut().chain(&mut free.breakdowns[0].rows) {
                r.converted_cost = Some(cost.into());
            }
            let card = Card::of(&a_link("cost"), &free, WINDOW, Some("en"));
            assert_eq!(card.figure, "$0.00", "{cost}");
            assert!(matches!(card.course, Course::Days(_)), "{card:?}");
            let card = Card::of(&a_link("requests"), &free, WINDOW, Some("en"));
            assert!(matches!(card.course, Course::Tiles(_)), "{card:?}");
        }
    }

    #[test]
    fn a_rate_and_tool_calls_keep_their_course_for_no_tiles_add_up_to_them() {
        let all = used(vec![part(Some("Checkout"), None, 60, 30)], (60, 30));
        for metric in ["errors", "cache", "tools"] {
            assert!(tiles(&all, metric, Locale::En).is_none(), "{metric}");
            assert_eq!(changed(&all.splits[0], metric, Locale::En), None);
        }
    }

    fn all_of(now: i64, before: i64) -> SharedPart {
        part(None, None, now, before)
    }

    fn a_link(metric: &str) -> SharedLink {
        let (id, at) = (uuid::Uuid::nil(), time::OffsetDateTime::UNIX_EPOCH);
        SharedLink {
            id,
            org_id: id,
            project_id: None,
            kind: "analytics".into(),
            member_id: None,
            title: "Northwind Labs usage".into(),
            created_by: id,
            created_at: at,
            expires_at: None,
            revoked_at: None,
            live: true,
            period_days: Some(30),
            from_day: None,
            to_day: None,
            snapshot: None,
            metric: metric.into(),
            show_costs: true,
            hide_members: false,
            hide_keys: false,
            hide_projects: false,
            hide_organization: false,
            audience: "anyone".into(),
            views: 0,
            last_opened_at: None,
            kept: None,
            token_key_id: None,
            leave_out: Vec::new(),
            detailed: true,
        }
    }

    /// Four projects with costs as they are, fractions of a cent included.
    fn priced() -> SharedData {
        let costs = ["710.092400", "216.651788", "98.187666", "66.190800"];
        let requests = [39_910, 24_974, 5_649, 20_300];
        let group = |i: usize| {
            let mut p = part(
                Some(["Research", "Checkout", "Tools", "Triage"][i]),
                None,
                requests[i],
                1,
            );
            p.used.sum.cost = Some(costs[i].into());
            p
        };
        let mut total = part(None, None, 90_833, 80_000);
        total.used.sum.cost = Some("1091.122654".into());
        SharedData {
            days: vec![SharedRow {
                key: Some("2026-12-01".into()),
                requests: 90_833,
                converted_cost: Some("1091.122654".into()),
                ..SharedRow::default()
            }],
            breakdowns: vec![SharedBreakdown {
                by: "project".into(),
                rows: (0..4)
                    .map(|i| SharedRow {
                        requests: requests[i].try_into().unwrap(),
                        converted_cost: Some(costs[i].into()),
                        ..SharedRow::default()
                    })
                    .collect(),
            }],
            splits: vec![split((0..4).map(group).collect(), total)],
            costs: true,
            currency: "USD".into(),
            ..SharedData::default()
        }
    }

    fn figures(card: &Card) -> Vec<String> {
        let Course::Tiles(tiles) = &card.course else {
            panic!("no tiles in {card:?}");
        };
        tiles.iter().map(|t| t.figure.clone()).collect()
    }

    const WINDOW: (Date, Date) = (date!(2026 - 11 - 29), date!(2026 - 12 - 28));

    #[test]
    fn the_tiles_carry_their_cents_and_add_up_to_the_sum() {
        let card = Card::of(&a_link("cost"), &priced(), WINDOW, Some("en"));
        assert_eq!(
            (card.figure.as_str(), card.unit.as_str()),
            ("$1,091.12", "")
        );
        assert_eq!(figures(&card), ["$710.09", "$216.65", "$164.38"]);
        let cents = |s: &str| s.replace(['$', ','], "").parse::<Decimal>().unwrap();
        let sum: Decimal = figures(&card).iter().map(|f| cents(f)).sum();
        assert_eq!(sum, cents(&card.figure));

        // However many there are, and wherever a fraction of a cent rounds to.
        for costs in [
            vec!["2.675"],
            vec!["10.334", "10.334"],
            vec!["10.334", "10.334", "10.334"],
            vec!["1.005001", "1.005001", "0.5", "0.5"],
        ] {
            let sum: Decimal = costs.iter().map(|c| c.parse::<Decimal>().unwrap()).sum();
            let groups = costs.iter().map(|_| part(Some("One"), None, 1, 1));
            let mut data = used(groups.collect(), (4, 4));
            for (g, cost) in data.splits[0].groups.iter_mut().zip(&costs) {
                g.whole.used.sum.cost = Some((*cost).into());
            }
            data.currency = "USD".into();
            data.days[0].converted_cost = Some(sum.to_string());
            let card = Card::of(&a_link("cost"), &data, WINDOW, Some("en"));
            let drawn: Decimal = figures(&card).iter().map(|f| cents(f)).sum();
            assert_eq!(
                drawn,
                cents(&card.figure),
                "{costs:?}: {:?}",
                figures(&card)
            );
        }
    }

    #[test]
    fn with_costs_hidden_the_picture_speaks_of_requests_alone() {
        let hidden = priced().without_costs();
        let card = Card::of(&a_link("cost"), &hidden, WINDOW, Some("en"));
        assert_eq!(
            (card.figure.as_str(), card.unit.as_str()),
            ("90,833", "requests")
        );
        // By requests, where by cost Tools would stand before Triage.
        assert_eq!(figures(&card), ["39,910", "24,974", "25,949"]);
        assert!(!format!("{card:?}").contains('$'), "{card:?}");
    }

    #[test]
    fn changes_say_less_and_as_much_and_name_the_time_before() {
        let said = |now, before, from: &str, locale| {
            let mut s = split(vec![], all_of(now, before));
            s.before_from = from.into();
            changed(&s, "requests", locale)
        };
        for (now, from, en, de) in [
            (
                90,
                "2026-11-22",
                "10% less than a week earlier",
                "10\u{a0}% weniger als eine Woche zuvor",
            ),
            (
                100,
                "2026-11-15",
                "As much as two weeks earlier",
                "So viel wie zwei Wochen zuvor",
            ),
            (
                150,
                "2026-08-30",
                "50% more than thirteen weeks earlier",
                "50\u{a0}% mehr als dreizehn Wochen zuvor",
            ),
            (
                150,
                "2026-10-18",
                "50% more than 6 weeks earlier",
                "50\u{a0}% mehr als 6 Wochen zuvor",
            ),
            (
                150,
                "2025-11-30",
                "50% more than a year earlier",
                "50\u{a0}% mehr als ein Jahr zuvor",
            ),
        ] {
            assert_eq!(said(now, 100, from, Locale::En).unwrap(), en);
            assert_eq!(said(now, 100, from, Locale::De).unwrap(), de);
        }
        assert_eq!(said(9, 0, "2026-11-22", Locale::En), None);
    }

    #[test]
    fn tiles_fill_the_board_and_leave_each_room_for_its_words() {
        for values in [vec![1], vec![9, 1], vec![98, 1, 1], vec![3, 3, 90]] {
            let values: Vec<Decimal> = values.into_iter().map(Decimal::from).collect();
            let at = places(&values);
            assert_eq!(at.len(), values.len());
            let (x, y, w, h) = BOARD;
            for (l, t, wide, high) in &at {
                assert!(*wide >= 180.0 && *high >= 100.0, "{at:?}");
                assert!(l + wide <= x + w + 0.1 && t + high <= y + h + 0.1, "{at:?}");
            }
        }
        assert!(places(&[]).is_empty());
    }

    #[test]
    fn a_name_the_font_cannot_write_is_left_out_whole() {
        let card = |name: &str| Card {
            figure: "9".into(),
            course: Course::Tiles(vec![Tile {
                name: name.into(),
                value: Decimal::from(9),
                figure: "9".into(),
                grew: true,
            }]),
            ..Card::default()
        };
        let drawn = |name: &str| svg(Some(&card(name)), Locale::En).unwrap();
        assert_eq!(drawn("结账助手"), drawn("研究代理"));
        assert_ne!(drawn("Checkout"), drawn("Docs"));
    }

    #[test]
    fn the_picture_is_a_png_of_1200_by_630() {
        let with = |course| Card {
            title: "October".into(),
            figure: "€1".into(),
            unit: "spent".into(),
            course,
            ..Card::default()
        };
        let cards = [
            Some(with(Course::Days(vec![1.0, 0.0, 3.0]))),
            Some(with(Course::Used(0.4))),
            Some(Card::default()),
            None,
        ];
        for card in &cards {
            let png = render(card.as_ref(), Some("de")).unwrap();
            assert_eq!(&png[1..4], b"PNG");
            let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
            let height = u32::from_be_bytes(png[20..24].try_into().unwrap());
            assert_eq!((width, height), (1200, 630));
        }
    }
}
