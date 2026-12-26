#![expect(clippy::unwrap_used, reason = "tests fail by panicking")]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use wordperch_speech_api::contract::{Bench, FIRST, Reply, Service, dropping_a_reading_stops_the_request};
use wordperch_speech_api::{Audio, Pending, Reading, Request, Speaker, Voice};

const LOOKS_BEFORE_IT_STOPS: usize = 3;

#[derive(Debug, Default)]
struct SlowToStop {
    looks: AtomicUsize,
}

impl Service for SlowToStop {
    fn replies(&self, reply: Reply) {
        assert_eq!(reply, Reply::Audio);
    }

    fn finishes(&self) {}

    fn asked(&self) -> Vec<String> {
        Vec::new()
    }

    fn abandoned(&self) -> bool {
        self.looks.fetch_add(1, Ordering::Relaxed) >= LOOKS_BEFORE_IT_STOPS
    }
}

#[derive(Debug)]
struct FirstPart;

impl Reading for FirstPart {
    fn audio(&self) -> Audio {
        Audio::Mp3
    }

    fn next(&mut self) -> Pending<'_, Option<Vec<u8>>> {
        Box::pin(async { Ok(Some(FIRST.to_vec())) })
    }
}

impl Speaker for SlowToStop {
    fn voices(&self) -> Pending<'_, Vec<Voice>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn speak(&self, _request: Request) -> Pending<'_, Box<dyn Reading>> {
        let reading: Box<dyn Reading> = Box::new(FirstPart);
        Box::pin(async { Ok(reading) })
    }
}

#[tokio::test]
async fn a_service_that_stops_a_little_later_is_waited_for() {
    let service = Arc::new(SlowToStop::default());
    let bench = Bench {
        service: Arc::<SlowToStop>::clone(&service),
        speaker: Arc::<SlowToStop>::clone(&service),
    };
    let checked = tokio::spawn(dropping_a_reading_stops_the_request(bench));
    checked.await.unwrap();
    assert_eq!(service.looks.load(Ordering::Relaxed), LOOKS_BEFORE_IT_STOPS + 1);
}
