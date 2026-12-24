use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::ensure;

const LONGEST: Duration = Duration::from_mins(12);

pub fn since(prepared_at: Option<u64>) -> Duration {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    prepared_at.map_or(Duration::ZERO, |at| now.saturating_sub(Duration::from_secs(at)))
}

pub fn check(age: Duration, waited: Duration, scenario: &str) -> anyhow::Result<()> {
    ensure!(
        age <= LONGEST,
        "the comparison took too long: \"{scenario}\" would start {} s after the servers' library was prepared, and the \
         limit is {} s. {} s went to waiting for new request windows. A server syncs a catalogue again after 15 minutes, \
         so two servers can't be compared past that",
        age.as_secs(),
        LONGEST.as_secs(),
        waited.as_secs()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{LONGEST, check, since};

    #[test]
    fn a_comparison_past_its_time_says_so() {
        let waited = Duration::from_secs(640);
        assert!(check(LONGEST, waited, "sign-in").is_ok());
        let late = check(LONGEST + Duration::from_secs(1), waited, "sign-in").map_err(|e| e.to_string());
        assert!(
            late.is_err_and(
                |why| why.starts_with("the comparison took too long: \"sign-in\" would start 721 s")
                    && why.contains("640 s went to waiting")
            ),
            "the message names the scenario and the wait"
        );
    }

    #[test]
    fn servers_without_a_time_are_new() {
        assert_eq!(since(None), Duration::ZERO);
        assert!(since(Some(0)) > LONGEST);
    }
}
