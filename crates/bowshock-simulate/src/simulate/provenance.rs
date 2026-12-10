//! The words for where a flight's site and weather values came from (see [`bowshock_model::Provenance`]): the compact line under
//! the Conditions' wind, and the detail in its tip.

use bowshock_model::{Provenance, SourceKind, ValueSource};
use chrono::{DateTime, FixedOffset, NaiveDate, NaiveDateTime, Utc};

/// The reader's clock: today's date and the computer's UTC offset, which turn the stored times into the ones the user's watch shows.
#[derive(Debug, Clone, Copy)]
pub struct Clock {
    /// Today, in the computer's time.
    pub today: NaiveDate,
    /// The computer's offset from UTC.
    pub offset: FixedOffset,
}

impl Clock {
    /// The computer's clock now.
    pub fn now() -> Clock {
        let now = chrono::Local::now();
        Clock { today: now.date_naive(), offset: *now.offset() }
    }
}

/// `14:00` for a time today, `11 Dec 14:00` for another day.
fn stamp(at: NaiveDateTime, clock: Clock) -> String {
    if at.date() == clock.today {
        at.format("%H:%M").to_string()
    } else {
        at.format("%-d %b %H:%M").to_string()
    }
}

/// The hour a forecast is for, as the clock of the site it is for (the stored offset is the site's own).
fn valid_at(source: &ValueSource, clock: Clock) -> Option<String> {
    let at = DateTime::parse_from_rfc3339(&source.valid).ok()?;
    Some(stamp(at.naive_local(), clock))
}

/// The time of the fetch on the computer's clock.
fn fetched_at(source: &ValueSource, clock: Clock) -> Option<String> {
    let at = DateTime::parse_from_rfc3339(&source.fetched).ok()?.with_timezone(&Utc);
    Some(stamp(at.with_timezone(&clock.offset).naive_local(), clock))
}

/// One source in a few words: `Typed`, `Imported from OpenRocket`, `Open-Meteo forecast for 14:00, fetched 09:12`. What the file
/// does not say is left out.
pub fn describe(source: &ValueSource, clock: Clock) -> String {
    match source.kind {
        SourceKind::Typed => "Typed".to_string(),
        SourceKind::Imported if source.service.is_empty() => "Imported".to_string(),
        SourceKind::Imported => format!("Imported from {}", source.service),
        SourceKind::Forecast => {
            let service = if source.service.is_empty() { "Forecast".to_string() } else { format!("{} forecast", source.service) };
            let mut out = service;
            if let Some(valid) = valid_at(source, clock) {
                out.push_str(&format!(" for {valid}"));
            }
            if let Some(fetched) = fetched_at(source, clock) {
                out.push_str(&format!(", fetched {fetched}"));
            }
            if !source.station.is_empty() {
                out.push_str(&format!(" · {}", source.station));
            }
            out
        }
    }
}

/// The full account of a source for a tip: `describe`, then the grid point and the stored times.
pub fn detail(source: &ValueSource, clock: Clock) -> String {
    let mut out = describe(source, clock);
    if source.kind == SourceKind::Forecast {
        if let Some(g) = source.grid {
            out.push_str(&format!("\nModel grid point {:.3}°, {:.3}° (not the launch site)", g.latitude, g.longitude));
        }
        if !source.valid.is_empty() {
            out.push_str(&format!("\nValid {}", source.valid));
        }
        if !source.fetched.is_empty() {
            out.push_str(&format!("\nFetched {} UTC", source.fetched.trim_end_matches('Z')));
        }
    }
    out
}

/// The lines under the wind row for `provenance`: one when every group has the same source, else one per source with the groups it
/// covers in front (`Wind: Typed`, `Site, temperature: Imported from OpenRocket`). Each is the text and its tip. Empty when nothing
/// is recorded.
pub fn lines(provenance: &Provenance, clock: Clock) -> Vec<(String, String)> {
    let groups = [("Site", &provenance.site), ("Wind", &provenance.wind), ("Temperature", &provenance.temperature)];
    let mut distinct: Vec<(Vec<&str>, &ValueSource)> = Vec::new();
    for (name, source) in groups {
        let Some(source) = source else { continue };
        match distinct.iter_mut().find(|(_, s)| *s == source) {
            Some((names, _)) => names.push(name),
            None => distinct.push((vec![name], source)),
        }
    }
    let everything = distinct.len() == 1 && distinct[0].0.len() == groups.len();
    distinct
        .into_iter()
        .map(|(names, source)| {
            let text = describe(source, clock);
            let detail = detail(source, clock);
            if everything {
                return (text, detail);
            }
            let mut label = names.join(", ").to_lowercase();
            if let Some(first) = label.get_mut(..1) {
                first.make_ascii_uppercase();
            }
            (format!("{label}: {text}"), format!("{label}\n{detail}"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_model::Location;

    fn clock() -> Clock {
        Clock { today: NaiveDate::from_ymd_opt(2026, 12, 10).unwrap(), offset: FixedOffset::west_opt(8 * 3600).unwrap() }
    }

    fn forecast() -> ValueSource {
        ValueSource {
            kind: SourceKind::Forecast,
            service: "Open-Meteo".to_string(),
            valid: "2026-12-10T14:00:00-08:00".to_string(),
            fetched: "2026-12-10T17:12:03Z".to_string(),
            grid: Some(Location { latitude: 35.352, longitude: -117.8184 }),
            ..ValueSource::default()
        }
    }

    #[test]
    fn a_source_is_described_in_a_few_words() {
        assert_eq!(describe(&ValueSource::typed(), clock()), "Typed");
        assert_eq!(describe(&ValueSource::imported("OpenRocket"), clock()), "Imported from OpenRocket");
        assert_eq!(describe(&forecast(), clock()), "Open-Meteo forecast for 14:00, fetched 09:12", "the fetch time is the computer's (UTC-8 here)");
        let tomorrow = ValueSource { valid: "2026-12-11T14:00:00-08:00".to_string(), ..forecast() };
        assert_eq!(describe(&tomorrow, clock()), "Open-Meteo forecast for 11 Dec 14:00, fetched 09:12");
        let bare = ValueSource { valid: String::new(), fetched: "garbled".to_string(), ..forecast() };
        assert_eq!(describe(&bare, clock()), "Open-Meteo forecast", "what the file does not say is left out");
        assert!(detail(&forecast(), clock()).contains("35.352°, -117.818°"));
    }

    #[test]
    fn groups_with_one_source_share_a_line() {
        let all = Provenance { site: Some(ValueSource::typed()), wind: Some(ValueSource::typed()), temperature: Some(ValueSource::typed()) };
        assert_eq!(lines(&all, clock()).into_iter().map(|l| l.0).collect::<Vec<_>>(), ["Typed"]);
        let mixed = Provenance { site: None, wind: Some(forecast()), temperature: Some(forecast()) };
        assert_eq!(lines(&mixed, clock()).into_iter().map(|l| l.0).collect::<Vec<_>>(), ["Wind, temperature: Open-Meteo forecast for 14:00, fetched 09:12"]);
        let split = Provenance { site: None, wind: Some(forecast()), temperature: Some(ValueSource::typed()) };
        let texts: Vec<String> = lines(&split, clock()).into_iter().map(|l| l.0).collect();
        assert_eq!(texts, ["Wind: Open-Meteo forecast for 14:00, fetched 09:12", "Temperature: Typed"]);
        assert!(lines(&Provenance::default(), clock()).is_empty());
    }
}
