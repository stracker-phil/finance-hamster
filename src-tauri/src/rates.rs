//! The ECB's euro reference rates (ADR 0117): fetched from the ECB into `rates.csv` in the config folder and
//! read from there, so they keep working offline.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::Duration;

use chrono::NaiveDate;

use crate::date;

const SOURCE: &str = "https://data-api.ecb.europa.eu/service/data/EXR/D..EUR.SP00.A";
const FIRST_DAY: NaiveDate = NaiveDate::from_ymd_opt(2020, 1, 1).unwrap();
/// The ECB quotes no rate on weekends and TARGET holidays; the last one before counts, up to this many days back.
const DAYS_BACK: i64 = 7;
const TIMEOUT: Duration = Duration::from_secs(60);

/// One currency's rate on a day: units of the currency per euro, as the ECB writes it (`1.1739`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rate {
    /// The day the ECB quoted it, on or before the day asked for.
    pub day: NaiveDate,
    pub per_euro: String,
}

impl Rate {
    /// `amount_cents` of the currency in euro cents, rounded half away from zero.
    pub fn to_eur_cents(&self, amount_cents: i64) -> Option<i64> {
        let millionths = parse_millionths(&self.per_euro)?;
        let scaled = i128::from(amount_cents) * 1_000_000;
        let half = i128::from(millionths) / 2;
        let cents = (scaled.abs() + half) / i128::from(millionths);
        i64::try_from(cents).ok().map(|c| c * amount_cents.signum())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rates(BTreeMap<NaiveDate, HashMap<String, String>>);

impl Rates {
    /// Reads the ECB's CSV, or `rates.csv` (the same columns); rows it can't read are skipped.
    pub fn parse(csv: &str) -> Self {
        let mut rates = Self::default();
        rates.extend(csv);
        rates
    }

    fn extend(&mut self, csv: &str) -> usize {
        let mut lines = csv.lines();
        let head: Vec<&str> = lines.next().unwrap_or_default().split(',').collect();
        let column = |name: &str| head.iter().position(|h| *h == name);
        let (Some(code), Some(day), Some(value)) = (
            column("CURRENCY"),
            column("TIME_PERIOD"),
            column("OBS_VALUE"),
        ) else {
            return 0;
        };
        let mut added = 0;
        for line in lines {
            let cells: Vec<&str> = line.split(',').collect();
            let (Some(c), Some(d), Some(v)) = (cells.get(code), cells.get(day), cells.get(value))
            else {
                continue;
            };
            let Some(d) = date::parse(d) else { continue };
            if parse_millionths(v).is_none() {
                continue;
            }
            self.0
                .entry(d)
                .or_default()
                .insert(c.to_string(), v.to_string());
            added += 1;
        }
        added
    }

    /// The last day with a quote.
    pub fn newest(&self) -> Option<NaiveDate> {
        self.0.keys().next_back().copied()
    }

    /// The rate of `currency` on `day`, or the last quote of the week before; None for euros or a currency the
    /// ECB doesn't quote.
    pub fn ecb(&self, currency: &str, day: NaiveDate) -> Option<Rate> {
        let code = currency.trim().to_uppercase();
        let from = day - chrono::Duration::days(DAYS_BACK);
        self.0.range(from..=day).rev().find_map(|(d, rates)| {
            rates.get(&code).map(|value| Rate {
                day: *d,
                per_euro: value.clone(),
            })
        })
    }

    fn to_csv(&self) -> String {
        let mut out = String::from("CURRENCY,TIME_PERIOD,OBS_VALUE\n");
        for (day, rates) in &self.0 {
            let mut codes: Vec<_> = rates.iter().collect();
            codes.sort();
            for (code, value) in codes {
                out.push_str(&format!("{code},{},{value}\n", date::iso(*day)));
            }
        }
        out
    }
}

fn shared() -> &'static RwLock<Arc<Rates>> {
    static RATES: OnceLock<RwLock<Arc<Rates>>> = OnceLock::new();
    RATES.get_or_init(Default::default)
}

pub fn current() -> Arc<Rates> {
    shared()
        .read()
        .map_or_else(|e| e.into_inner().clone(), |r| r.clone())
}

/// Makes `rates` the ones `current` gives.
pub fn install(rates: Rates) {
    let rates = Arc::new(rates);
    match shared().write() {
        Ok(mut r) => *r = rates,
        Err(e) => *e.into_inner() = rates,
    }
}

/// The day of the last fetch that reached the ECB, while the app runs.
fn checked() -> &'static RwLock<Option<NaiveDate>> {
    static CHECKED: OnceLock<RwLock<Option<NaiveDate>>> = OnceLock::new();
    CHECKED.get_or_init(Default::default)
}

/// The last day whose rate is final: the newest quote, or the day before the last fetch, since the ECB never
/// quotes a day once it has passed (weekends, holidays).
pub fn settled_through() -> Option<NaiveDate> {
    let checked = checked()
        .read()
        .map_or_else(|e| *e.into_inner(), |c| *c)
        .and_then(|d| d.pred_opt());
    current().newest().max(checked)
}

fn file(dir: &Path) -> PathBuf {
    dir.join("rates.csv")
}

/// Reads the rates fetched earlier from `dir` (the config folder); none yet is fine.
pub fn load(dir: &Path) {
    if let Ok(text) = std::fs::read_to_string(file(dir)) {
        install(Rates::parse(&text));
    }
}

/// Fetches the days after the newest known one (all since 2020 the first time), stores them in `dir` and
/// installs them; the request carries only that date. Returns the rates added.
#[allow(clippy::disallowed_types, clippy::disallowed_methods)]
pub fn refresh(dir: &Path) -> Result<usize, String> {
    let mut rates = (*current()).clone();
    let from = rates
        .newest()
        .and_then(|d| d.succ_opt())
        .unwrap_or(FIRST_DAY);
    let url = format!(
        "{SOURCE}?startPeriod={}&format=csvdata&detail=dataonly",
        date::iso(from)
    );
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .https_only(true)
        .max_redirects(0)
        .build()
        .new_agent();
    let csv = agent
        .get(&url)
        .call()
        .and_then(|mut answer| {
            answer
                .body_mut()
                .with_config()
                .limit(64 << 20)
                .read_to_string()
        })
        .map_err(fetch_failure)?;
    let added = rates.extend(&csv);
    match checked().write() {
        Ok(mut c) => *c = Some(chrono::Local::now().date_naive()),
        Err(e) => *e.into_inner() = Some(chrono::Local::now().date_naive()),
    }
    if added == 0 {
        return Ok(0);
    }
    crate::store::json_file::write_private_file(&file(dir), rates.to_csv().as_bytes())
        .map_err(|e| format!("{:?}", e.kind()))?;
    install(rates);
    Ok(added)
}

/// The failure as the log shows it: a status code or a class, never the URL or the server's text.
fn fetch_failure(e: ureq::Error) -> String {
    match e {
        ureq::Error::StatusCode(code) => format!("HTTP {code}"),
        ureq::Error::Timeout(_) => "timeout".into(),
        ureq::Error::Io(e) => format!("{:?}", e.kind()),
        _ => "request failed".into(),
    }
}

/// `1.1739` as 1_173_900; None for anything but a plain positive decimal.
fn parse_millionths(text: &str) -> Option<i64> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    if whole.is_empty()
        || fraction.len() > 6
        || !(whole.chars().chain(fraction.chars())).all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let value: i64 = format!("{whole}{fraction:0<6}").parse().ok()?;
    (value > 0).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::rates::FIXTURE;
    use crate::test_support::temp_config_dir;

    fn day(text: &str) -> NaiveDate {
        date::parse(text).unwrap()
    }

    fn rate(on: &str, per_euro: &str) -> Rate {
        Rate {
            day: day(on),
            per_euro: per_euro.into(),
        }
    }

    fn per_euro(text: &str) -> Rate {
        rate("2026-01-21", text)
    }

    #[test]
    fn a_quoted_day_gives_its_own_rate() {
        assert_eq!(
            Rates::parse(FIXTURE).ecb("USD", day("2026-01-22")),
            Some(rate("2026-01-22", "1.1720"))
        );
    }

    #[test]
    fn a_weekend_gives_the_last_quote_with_its_day() {
        let rates = Rates::parse(FIXTURE);

        for (asked, quoted) in [("2026-01-24", "1.1742"), ("2026-01-25", "1.1742")] {
            assert_eq!(
                rates.ecb("USD", day(asked)),
                Some(rate("2026-01-23", quoted)),
                "{asked}"
            );
        }
    }

    #[test]
    fn a_lowercase_or_padded_code_finds_the_rate() {
        let rates = Rates::parse(FIXTURE);

        for code in ["usd", "Usd", " USD "] {
            assert_eq!(
                rates.ecb(code, day("2026-01-21")),
                Some(rate("2026-01-21", "1.1739")),
                "{code}"
            );
        }
    }

    #[test]
    fn euros_and_unknown_currencies_have_no_rate() {
        let rates = Rates::parse(FIXTURE);

        for code in ["EUR", "XYZ", ""] {
            assert_eq!(rates.ecb(code, day("2026-01-21")), None, "{code}");
        }
    }

    #[test]
    fn a_day_more_than_a_week_after_the_last_quote_has_no_rate() {
        let rates = Rates::parse(FIXTURE);

        assert_eq!(
            rates.ecb("USD", day("2026-01-30")),
            Some(rate("2026-01-23", "1.1742"))
        );
        assert_eq!(rates.ecb("USD", day("2026-01-31")), None);
    }

    #[test]
    fn a_day_before_the_first_quote_has_no_rate() {
        assert_eq!(Rates::parse(FIXTURE).ecb("USD", day("2026-01-20")), None);
    }

    #[test]
    fn the_newest_day_is_the_last_one_with_any_quote() {
        assert_eq!(Rates::parse(FIXTURE).newest(), Some(day("2026-01-26")));
        assert_eq!(Rates::default().newest(), None);
    }

    #[test]
    fn rows_with_a_bad_day_or_value_are_skipped() {
        let csv = "\
CURRENCY,TIME_PERIOD,OBS_VALUE
USD,2026-01-21,1.1739
USD,not-a-day,1.1000
USD,2026-01-22,
USD,2026-01-23,abc
USD,2026-01-24,0
USD,2026-01-25
JPY,2026-01-22,184.01
";

        let rates = Rates::parse(csv);

        assert_eq!(rates.newest(), Some(day("2026-01-22")));
        assert_eq!(
            rates.ecb("USD", day("2026-01-22")),
            Some(rate("2026-01-21", "1.1739"))
        );
        assert_eq!(
            rates.ecb("JPY", day("2026-01-22")),
            Some(rate("2026-01-22", "184.01"))
        );
    }

    #[test]
    fn columns_are_found_by_name_in_any_order() {
        let csv = "OBS_VALUE,EXTRA,TIME_PERIOD,CURRENCY\n1.1739,x,2026-01-21,USD\n";

        assert_eq!(
            Rates::parse(csv).ecb("USD", day("2026-01-21")),
            Some(rate("2026-01-21", "1.1739"))
        );
    }

    #[test]
    fn a_header_without_the_columns_gives_empty_rates() {
        for csv in [
            "KEY,FREQ,OBS_VALUE\nEXR.D.USD,D,1.1739\n",
            "CURRENCY,TIME_PERIOD\nUSD,2026-01-21\n",
            "",
        ] {
            assert_eq!(Rates::parse(csv), Rates::default(), "{csv:?}");
        }
    }

    #[test]
    fn rates_read_from_the_folder_are_the_ones_current_gives() {
        let dir = temp_config_dir();
        std::fs::write(dir.path().join("rates.csv"), FIXTURE).unwrap();

        load(dir.path());

        assert_eq!(*current(), Rates::parse(FIXTURE));
    }

    #[test]
    fn the_stored_csv_reads_back_to_the_same_rates() {
        let rates = Rates::parse(FIXTURE);

        assert_eq!(Rates::parse(&rates.to_csv()), rates);
    }

    #[test]
    fn an_amount_converts_to_euro_cents_rounded() {
        for (rate, cents, expected) in [
            (per_euro("1.1720"), 4_800, Some(4_096)),
            (per_euro("1.1742"), 4_800, Some(4_088)),
            (per_euro("1.1739"), 0, Some(0)),
            (per_euro("2"), 1, Some(1)),
            (per_euro("2"), 3, Some(2)),
            (per_euro("183.45"), 100_000, Some(545)),
        ] {
            assert_eq!(
                rate.to_eur_cents(cents),
                expected,
                "{} for {cents}",
                rate.per_euro
            );
        }
    }

    #[test]
    fn a_negative_amount_rounds_away_from_zero_like_a_positive_one() {
        assert_eq!(per_euro("1.1720").to_eur_cents(-4_800), Some(-4_096));
        assert_eq!(per_euro("2").to_eur_cents(-1), Some(-1));
    }

    #[test]
    fn a_rate_that_is_not_a_plain_positive_decimal_converts_nothing() {
        for text in ["", "abc", "0", "-1.5", "1.1234567", "1e3"] {
            assert_eq!(per_euro(text).to_eur_cents(100), None, "{text:?}");
        }
    }
}
