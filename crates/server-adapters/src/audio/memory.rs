//! How much audio may be held in memory (ADR-016, amendment).

/// Where the system does not say what is available.
const UNKNOWN: u64 = 1 << 30;

/// The largest decoded recording to hold in memory now, in bytes: half of what is available,
/// counting the `held` bytes of the audio loaded before, which come free.
pub(super) fn budget(held: u64) -> u64 {
    available().map_or(UNKNOWN, |available| (available + held) / 2)
}

/// Only Linux says so in a file; elsewhere `None`.
fn available() -> Option<u64> {
    parse_available(&std::fs::read_to_string("/proc/meminfo").ok()?)
}

fn parse_available(meminfo: &str) -> Option<u64> {
    let line = meminfo
        .lines()
        .find_map(|line| line.strip_prefix("MemAvailable:"))?;
    let kilobytes: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
    Some(kilobytes * 1_024)
}

#[cfg(test)]
mod tests {
    use super::parse_available;

    #[test]
    fn the_available_memory_is_read_in_bytes() {
        let meminfo = "MemTotal:  473000 kB\nMemAvailable:    2048 kB\n";
        assert_eq!(parse_available(meminfo), Some(2_097_152));
        assert_eq!(parse_available("MemTotal: 1 kB\n"), None);
    }
}
