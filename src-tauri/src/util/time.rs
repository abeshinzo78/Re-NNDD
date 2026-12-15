use std::time::{SystemTime, SystemTimeError, UNIX_EPOCH};

use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;

pub fn try_now_unix_secs() -> Result<i64, SystemTimeError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
}

pub fn now_unix_secs() -> i64 {
    try_now_unix_secs().unwrap_or(0)
}

pub fn parse_rfc3339(s: &str) -> Option<OffsetDateTime> {
    OffsetDateTime::parse(s, &Rfc3339).ok()
}

pub fn rfc3339_to_unix(s: &str) -> Option<i64> {
    parse_rfc3339(s).map(OffsetDateTime::unix_timestamp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc3339_to_unix_handles_offsets_and_fractions() {
        assert_eq!(
            rfc3339_to_unix("2024-01-02T03:04:05+09:00"),
            Some(1_704_132_245)
        );
        assert_eq!(rfc3339_to_unix("2024-01-02T03:04:05Z"), Some(1_704_164_645));
        assert_eq!(
            rfc3339_to_unix("2024-01-02T03:04:05.678+09:00"),
            Some(1_704_132_245)
        );
        assert_eq!(rfc3339_to_unix("1970-01-01T09:00:00+09:00"), Some(0));
        assert_eq!(rfc3339_to_unix("not a date"), None);
        assert_eq!(rfc3339_to_unix("2024-01-02"), None);
    }

    #[test]
    fn now_is_after_the_epoch() {
        assert!(now_unix_secs() > 0);
        assert!(try_now_unix_secs().is_ok());
    }
}
