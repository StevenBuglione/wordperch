use std::net::TcpListener;
use std::process;
use std::sync::atomic::{AtomicU32, Ordering};

const FIRST: u32 = 20_000;
const COUNT: u32 = 10_000;

static TAKEN: AtomicU32 = AtomicU32::new(0);

#[must_use]
pub fn unclaimed() -> u16 {
    (0..COUNT)
        .map(|_| process::id().wrapping_add(TAKEN.fetch_add(1, Ordering::Relaxed)))
        .filter_map(|n| u16::try_from(FIRST + n % COUNT).ok())
        .find(|port| TcpListener::bind(("127.0.0.1", *port)).is_ok())
        .unwrap_or_else(|| unreachable!("every port below the range the system hands out is taken"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_port_is_free_new_each_time_and_never_one_the_system_hands_out() {
        let ports = [unclaimed(), unclaimed(), unclaimed()];
        for port in ports {
            assert!((20_000..30_000).contains(&port), "{port}");
        }
        assert!(ports[0] != ports[1] && ports[1] != ports[2] && ports[0] != ports[2]);
        let held = TcpListener::bind(("127.0.0.1", unclaimed())).unwrap();
        assert_ne!(unclaimed(), held.local_addr().unwrap().port());
    }
}
