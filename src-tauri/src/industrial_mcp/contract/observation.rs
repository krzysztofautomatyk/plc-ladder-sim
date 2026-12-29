//! Values with their quality, time and age.

use super::*;

// ---------------------------------------------------------------------------
// Results
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TagInfo {
    pub tag_id: String,
    pub name: String,
    pub address: String,
    pub r#type: &'static str,
    /// The tag table has no units.
    pub unit: Option<String>,
    pub comment: String,
}
impl TagInfo {
    pub fn of(tag: &PlcSymbol) -> Self {
        Self {
            tag_id: tag.id.clone(),
            name: clean_text(&tag.name, MAX_NAME_CHARS),
            address: address_text(tag.area, tag.index),
            r#type: Encoding::of(tag.area, tag.data_type).name(),
            unit: None,
            comment: clean_text(&tag.comment, MAX_COMMENT_CHARS),
        }
    }
}

/// How the value of a tag is read out of its place in the image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Bool,
    Uint16,
    Int16,
    /// `d_int`, for which the project defines no word order, or a type that does
    /// not fit the area. Its value is never guessed.
    Unsupported,
}
impl Encoding {
    pub fn of(area: MemArea, data_type: DataType) -> Self {
        let is_bit = matches!(area, MemArea::Coil | MemArea::Discrete | MemArea::MemoryBit);
        match (is_bit, data_type) {
            (true, DataType::Bool) => Self::Bool,
            (false, DataType::Word) => Self::Uint16,
            (false, DataType::Int) => Self::Int16,
            _ => Self::Unsupported,
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Bool => "bool",
            Self::Uint16 => "uint16",
            Self::Int16 => "int16",
            Self::Unsupported => "unsupported",
        }
    }

    fn decode(self, value: PointValue) -> Option<Value> {
        match (self, value) {
            (Self::Bool, PointValue::Bit(bit)) => Some(json!(bit)),
            (Self::Uint16, PointValue::Word(word)) => Some(json!(word)),
            (Self::Int16, PointValue::Word(word)) => Some(json!(word as i16)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Quality {
    Good,
    /// Read correctly, but no finished scan of a running program stands behind it.
    Uncertain,
    Bad,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Freshness {
    Fresh,
    Stale,
    Unknown,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TagValue {
    pub tag_id: String,
    pub value: Option<Value>,
    pub r#type: &'static str,
    pub unit: Option<String>,
    /// Always null: the process image keeps no time per value.
    pub source_timestamp_utc: Option<String>,
    pub received_at_utc: Option<String>,
    pub acquisition_age_ms: Option<u64>,
    pub source_age_ms: Option<u64>,
    pub freshness_basis: &'static str,
    pub quality: Quality,
    pub source_status: String,
    pub freshness: Freshness,
    /// Number of the scan, as text because it may exceed what JSON readers keep.
    pub sequence: String,
    pub provenance: &'static str,
}

/// What holds for every value of one read.
pub struct Observation {
    now: DateTime<Utc>,
    pub(super) quality: Quality,
    status: String,
    age: Option<Duration>,
    pub(super) freshness: Freshness,
    sequence: String,
}
impl Observation {
    pub fn new(read: &PointRead, max_age: Duration, now: DateTime<Utc>) -> Self {
        let (quality, status) = match read.run_state {
            // Until the first scan ends, the image is what an earlier run left,
            // perhaps in the middle of a scan.
            PlcRunState::Run if read.scan_age.is_none() => {
                (Quality::Uncertain, "RUN_NO_SCAN_YET".to_string())
            }
            PlcRunState::Run => (Quality::Good, "RUN".to_string()),
            PlcRunState::Stop => (Quality::Uncertain, "STOP".to_string()),
            PlcRunState::Fault => (Quality::Bad, format!("FAULT:{}", read.fault_code)),
        };
        Self {
            now,
            quality,
            status,
            age: read.scan_age,
            // The exact ages are compared, not the rounded ones, so a limit of 0
            // is never met.
            freshness: match read.scan_age {
                None => Freshness::Unknown,
                Some(age) if !max_age.is_zero() && age <= max_age => Freshness::Fresh,
                Some(_) => Freshness::Stale,
            },
            sequence: read.scan_count.to_string(),
        }
    }

    pub fn observed_at(&self) -> String {
        timestamp(self.now)
    }

    fn age_ms(&self) -> Option<u64> {
        // Rounded up: an age must not look smaller than it is.
        self.age
            .map(|age| u64::try_from(age.as_micros().div_ceil(1_000)).unwrap_or(u64::MAX))
    }

    fn acquired_at(&self) -> Option<String> {
        let age = chrono::Duration::from_std(self.age?).ok()?;
        self.now.checked_sub_signed(age).map(timestamp)
    }

    pub fn value(
        &self,
        tag_id: &str,
        encoding: Encoding,
        point: &Result<PointValue, MemoryError>,
    ) -> TagValue {
        let (value, quality, status) = match point {
            Err(_) => (None, Quality::Bad, "ADDRESS_OUT_OF_RANGE".to_string()),
            Ok(point) => match encoding.decode(*point) {
                None => (None, Quality::Unknown, "TYPE_UNSUPPORTED".to_string()),
                // A bad value is not shown at all, so nobody takes it for a
                // current one.
                Some(_) if self.quality == Quality::Bad => {
                    (None, self.quality, self.status.clone())
                }
                Some(value) => (Some(value), self.quality, self.status.clone()),
            },
        };
        TagValue {
            tag_id: tag_id.to_string(),
            value,
            r#type: encoding.name(),
            unit: None,
            source_timestamp_utc: None,
            received_at_utc: self.acquired_at(),
            acquisition_age_ms: self.age_ms(),
            source_age_ms: None,
            freshness_basis: if self.age.is_some() {
                "verified-acquisition"
            } else {
                "unknown"
            },
            quality,
            source_status: status,
            freshness: self.freshness,
            sequence: self.sequence.clone(),
            provenance: "simulated",
        }
    }

    pub fn health(&self, cycle_ms: u32, last_scan_us: u64) -> Value {
        json!({
            "assetId": ASSET_ID,
            "observedAtUtc": self.observed_at(),
            "sourceStatus": self.status,
            "quality": self.quality,
            "freshness": self.freshness,
            "acquisitionAgeMs": self.age_ms(),
            "sequence": self.sequence,
            "cycleMs": cycle_ms,
            "lastScanUs": last_scan_us,
            "provenance": "simulated",
        })
    }
}

fn timestamp(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Millis, true)
}
