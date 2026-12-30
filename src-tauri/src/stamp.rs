//! Moments of time, and the texts of them that are in files.
//!
//! The hashes of the audit trail are made of such a text, so its form never changes: as many
//! digits behind the point as are needed, but always 0, 3, 6 or 9 of them.

use jiff::{tz::TimeZone, SignedDuration, Timestamp, ZonedDateTime};
use serde::{de, Deserialize, Deserializer, Serialize, Serializer};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Stamp(Timestamp);

impl Stamp {
    pub fn now() -> Self {
        Self(Timestamp::now())
    }

    pub fn from_seconds(seconds: i64) -> Option<Self> {
        Timestamp::from_second(seconds).ok().map(Self)
    }

    fn text(self, digits: usize) -> String {
        let point = match digits {
            0 => String::new(),
            n => format!("%.{n}f"),
        };
        self.utc(&format!("%Y-%m-%dT%H:%M:%S{point}"))
    }

    fn digits(self) -> usize {
        match self.0.subsec_nanosecond() {
            0 => 0,
            n if n % 1_000_000 == 0 => 3,
            n if n % 1_000 == 0 => 6,
            _ => 9,
        }
    }

    /// `2026-12-30T06:33:09.120+00:00`
    pub fn to_rfc3339(self) -> String {
        format!("{}+00:00", self.text(self.digits()))
    }

    /// `2026-12-30T06:33:09.120Z`, always with thousandths.
    pub fn to_millis_text(self) -> String {
        format!("{}Z", self.text(3))
    }

    /// In the words of `strftime`, for names of files.
    pub fn utc(self, format: &str) -> String {
        self.0
            .to_zoned_datetime(TimeZone::UTC)
            .strftime(format)
            .to_string()
    }

    pub fn millis(self) -> i64 {
        self.0.as_millisecond()
    }

    /// `None` before the first moment that there is.
    pub fn before(self, age: Duration) -> Option<Self> {
        let age = SignedDuration::try_from(age).ok()?;
        self.0.checked_sub(age).ok().map(Self)
    }

    pub fn after_days(self, days: i64) -> Option<Self> {
        let time = SignedDuration::from_hours(days.checked_mul(24)?);
        self.0.checked_add(time).ok().map(Self)
    }
}

/// The clock on the wall of the user, in the words of `strftime`.
pub fn local(format: &str) -> String {
    ZonedDateTime::now().strftime(format).to_string()
}

impl Serialize for Stamp {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&format!("{}Z", self.text(self.digits())))
    }
}

impl<'de> Deserialize<'de> for Stamp {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map(Self).map_err(de::Error::custom)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn texts_have_the_form_of_the_files_so_far() {
        for (text, short) in [
            ("2026-12-30T06:33:09", "2026-12-30T06:33:09.000Z"),
            ("2026-12-30T06:33:09.120", "2026-12-30T06:33:09.120Z"),
            ("2026-12-30T06:33:09.123456", "2026-12-30T06:33:09.123Z"),
            ("2026-12-30T06:33:09.123456700", "2026-12-30T06:33:09.123Z"),
            ("2026-12-30T06:33:09.000000005", "2026-12-30T06:33:09.000Z"),
        ] {
            let json = format!("\"{text}Z\"");
            let stamp: Stamp = serde_json::from_str(&json).unwrap();
            assert_eq!(serde_json::to_string(&stamp).unwrap(), json);
            assert_eq!(stamp.to_rfc3339(), format!("{text}+00:00"));
            assert_eq!(stamp.to_millis_text(), short);
        }
        // Another offset is the same moment.
        let read = |text: &str| serde_json::from_str::<Stamp>(text);
        assert_eq!(
            read("\"2026-12-30T08:33:09+02:00\"").unwrap(),
            read("\"2026-12-30T06:33:09Z\"").unwrap()
        );
        assert!(read("\"tomorrow\"").is_err() && read("7").is_err());
    }

    #[test]
    fn days_and_ages_are_added_and_taken_away() {
        let stamp = Stamp::from_seconds(1_798_612_389).unwrap();
        assert_eq!(stamp.utc("%Y%m%d-%H%M%S%3f"), "20261230-063309000");
        assert_eq!(stamp.after_days(2).unwrap().utc("%Y-%m-%d"), "2027-01-01");
        let earlier = stamp.before(Duration::from_millis(1)).unwrap();
        assert_eq!(earlier.millis(), stamp.millis() - 1);
        assert_eq!(stamp.before(Duration::MAX), None);
        assert_eq!(local("%Y").len(), 4);
    }
}
