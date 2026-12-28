use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::time::Instant;

use super::super::rounds::{EVERY, Missed, Rounds};

const HOUR: Duration = Duration::from_hours(1);

#[derive(Clone, Copy)]
enum Does {
    Answers,
    FailsFirst(usize),
    IsBusy(u64),
    Hangs(u64),
    Breaks,
}

#[derive(Clone, Default)]
struct Looked(Arc<Mutex<BTreeMap<&'static str, Vec<u64>>>>);

impl Looked {
    fn at(&self, name: &str) -> Vec<u64> {
        self.0.lock().unwrap().get(name).cloned().unwrap_or_default()
    }

    async fn look(self, began: Instant, name: &'static str, does: Does) -> Result<(), Missed> {
        let turn = {
            let mut all = self.0.lock().unwrap();
            let looks = all.entry(name).or_default();
            looks.push(began.elapsed().as_secs());
            looks.len()
        };
        match does {
            Does::Answers => Ok(()),
            Does::FailsFirst(times) if turn > times => Ok(()),
            Does::FailsFirst(_) => Err(Missed::default()),
            Does::IsBusy(seconds) => Err(Missed {
                wait: Duration::from_secs(seconds),
            }),
            Does::Hangs(seconds) => {
                tokio::time::sleep(Duration::from_secs(seconds)).await;
                Err(Missed::default())
            }
            Does::Breaks => panic!("it broke"),
        }
    }
}

struct Server {
    rounds: Rounds,
    began: Instant,
    looked: Looked,
    there: Vec<(&'static str, Does)>,
}

impl Server {
    fn with(there: &[(&'static str, Does)]) -> Self {
        let mut rounds = Rounds::new();
        rounds.ask();
        Self {
            rounds,
            began: Instant::now(),
            looked: Looked::default(),
            there: there.to_vec(),
        }
    }

    async fn runs(&mut self, long: Duration) {
        let end = Instant::now() + long;
        while tokio::time::timeout_at(end, self.rounds.due()).await.is_ok() {
            let there = self
                .there
                .iter()
                .map(|(name, does)| ((*name).to_owned(), (*name, *does)));
            let (all, looked, began) = (self.rounds.lists(), self.looked.clone(), self.began);
            self.rounds.go(all, there.collect(), |(name, does)| {
                looked.clone().look(began, name, does)
            });
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_plugin_that_failed_once_is_looked_at_again_ten_seconds_later() {
    let mut server = Server::with(&[("films", Does::FailsFirst(1)), ("other", Does::Answers)]);
    server.runs(Duration::from_mins(14)).await;
    assert_eq!(server.looked.at("films"), [0, 10]);
    assert_eq!(
        server.looked.at("other"),
        [0],
        "only the one that failed is asked again"
    );
    server.runs(EVERY).await;
    assert_eq!(server.looked.at("films"), [0, 10, 900]);
}

#[tokio::test(start_paused = true)]
async fn one_that_keeps_failing_is_asked_less_and_less_and_starts_over_once_it_answered() {
    let mut server = Server::with(&[("films", Does::FailsFirst(usize::MAX))]);
    server.runs(HOUR).await;
    let looks = server.looked.at("films");
    assert_eq!(looks, [0, 10, 70, 370, 900, 1800, 2700], "no tight loop");

    let mut server = Server::with(&[("films", Does::FailsFirst(3))]);
    server.runs(Duration::from_secs(380)).await;
    server.there = vec![("films", Does::FailsFirst(5))];
    server.runs(Duration::from_secs(600)).await;
    assert_eq!(server.looked.at("films"), [0, 10, 70, 370, 900, 910]);
}

#[tokio::test(start_paused = true)]
async fn a_busy_service_gets_the_time_it_asks_for() {
    let mut server = Server::with(&[("films", Does::IsBusy(90))]);
    server.runs(Duration::from_secs(200)).await;
    assert_eq!(server.looked.at("films"), [0, 90, 180]);
}

#[tokio::test(start_paused = true)]
async fn one_that_hangs_or_breaks_keeps_no_other_waiting() {
    let mut server = Server::with(&[
        ("breaks", Does::Breaks),
        ("films", Does::Answers),
        ("hangs", Does::Hangs(300)),
    ]);
    server.runs(Duration::from_secs(20)).await;
    server.rounds.ask();
    server.runs(Duration::from_secs(320)).await;
    assert_eq!(server.looked.at("films"), [0, 20]);
    assert_eq!(server.looked.at("hangs"), [0, 310], "asked for while it was hanging");
    assert_eq!(server.looked.at("breaks"), [0, 10, 20, 320]);
}

#[tokio::test(start_paused = true)]
async fn many_requests_at_once_are_one_look_and_a_removed_plugin_is_left_alone() {
    let mut server = Server::with(&[("films", Does::Answers), ("gone", Does::Hangs(60))]);
    for _ in 0..50 {
        server.rounds.ask();
        server.runs(Duration::from_millis(100)).await;
    }
    server.runs(Duration::from_secs(10)).await;
    assert_eq!(server.looked.at("films"), [0, 5]);
    server.there.pop();
    server.rounds.ask();
    server.runs(Duration::from_mins(14)).await;
    assert_eq!(server.looked.at("gone"), [0]);
    let films = server.looked.at("films");
    assert_eq!(films, [0, 5, 15, 60], "its last answer is tidied away");
}

#[tokio::test(start_paused = true)]
async fn a_list_that_can_not_be_read_is_tried_again_and_nothing_is_asked_meanwhile() {
    let mut server = Server::with(&[("films", Does::Answers)]);
    server.rounds.due().await;
    server.rounds.unlisted();
    server.runs(Duration::from_secs(60)).await;
    assert_eq!(server.looked.at("films"), [10]);
}
