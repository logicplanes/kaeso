use kaeso_mail::Locale;
use kaeso_store::pg::shared_links::SharedLink;
use rust_decimal::Decimal;
use time::Date;

use super::data::{SharedData, SharedLimit, SharedRow};
use super::lettering::Lettering;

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
    course: Course,
}

#[derive(Clone, Debug, Default, PartialEq)]
enum Course {
    /// The metric of each day of the period.
    Days(Vec<f64>),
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
        let (figure, unit, course) = if days {
            let metric = match link.metric.as_str() {
                "cost" if !data.costs => "requests",
                m => m,
            };
            let (figure, unit) = total(&data.days, metric, &data.currency, locale);
            (
                figure,
                unit,
                Course::Days(series(&data.days, window, metric)),
            )
        } else {
            budget(&data.limits, locale).unwrap_or_default()
        };
        Card {
            title: link.title.clone(),
            kind,
            period,
            figure,
            unit,
            course,
        }
    }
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
        Course::None => String::new(),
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

    use super::*;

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
