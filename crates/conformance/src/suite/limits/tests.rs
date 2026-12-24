use super::{Left, MARGIN, SETTLE, renewal, until_new};

const PERIOD: f64 = 60.0;

const fn left(seconds: f64, requests: u32) -> Left {
    Left { seconds, requests }
}

fn waits(windows: &[Option<Left>], needed: u32, expected: Option<f64>) {
    let found = renewal(windows, needed);
    let close = match (found, expected) {
        (Some(found), Some(expected)) => (found - expected).abs() < 1e-6,
        (None, None) => true,
        _ => false,
    };
    assert!(close, "{windows:?} waits {found:?}, not {expected:?}");
}

#[test]
fn both_windows_go_on_or_both_start_again() {
    waits(&[Some(left(50.0, 100)), Some(left(55.0, 100))], 40, None);
    waits(&[Some(left(50.0, 100)), Some(left(55.0, 39))], 40, Some(55.0 + SETTLE));
    waits(&[Some(left(-1.0, 100)), Some(left(35.0, 100))], 40, Some(35.0 + SETTLE));
    waits(&[Some(left(50.0, 100)), Some(left(-1.0, 100))], 40, Some(50.0 + SETTLE));
    waits(
        &[Some(left(50.0, 100)), Some(left(MARGIN - 1.0, 100))],
        40,
        Some(50.0 + SETTLE),
    );
    waits(&[Some(left(-1.0, 100)), Some(left(-1.0, 100))], 40, Some(0.0));
    waits(&[None, None], 40, Some(0.0));
    waits(&[None], 40, Some(0.0));
}

struct Side {
    opened: Option<f64>,
}

impl Side {
    fn left(&self, now: f64) -> Option<Left> {
        self.opened.map(|at| Left {
            seconds: at + PERIOD - now,
            requests: 100,
        })
    }
}

#[test]
fn windows_that_slipped_apart_cost_one_wait_and_not_one_per_scenario() {
    let (mut a, mut b) = (Side { opened: Some(-35.0) }, Side { opened: Some(0.0) });
    let (mut now, mut waited) = (0.0, Vec::new());
    for _ in 0..12 {
        now += 5.0;
        let wait = renewal(&[a.left(now), b.left(now)], 40);
        if let Some(wait) = wait {
            now += wait;
            a.opened = Some(now);
        }
        now += 1.0;
        if wait.is_some() {
            let own = until_new(&[b.left(now)]);
            assert!(own < f64::EPSILON, "the second server waited {own} s of its own");
            b.opened = Some(now);
        }
        waited.push(wait.unwrap_or_default());
        now += 1.0;
    }
    let long = waited.iter().filter(|wait| **wait > MARGIN + 5.0).count();
    assert_eq!(long, 1, "{waited:?}");
}
