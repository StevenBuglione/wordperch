use std::time::{Duration, Instant};

use super::{Bench, SONGS, wav};
use crate::{Failure, Info, Item, View};

const SOON: Duration = Duration::from_secs(10);

async fn songs(bench: &Bench) -> Vec<(Item, Vec<u8>)> {
    let mut found = Vec::new();
    for item in bench.all(&View::Tracks, 100).await {
        let song = SONGS.iter().find(|song| song.title == item.title);
        found.push((item, wav(song.expect("a song on the shelf"))));
    }
    found
}

async fn played(bench: &Bench, track: &str, offset: u64) -> Result<(Info, Vec<u8>), Failure> {
    let mut audio = bench.source.open(track, offset).await?;
    let mut bytes = Vec::new();
    while let Some(part) = audio.next().await? {
        assert!(!part.is_empty(), "an empty part");
        bytes.extend(part);
    }
    assert_eq!(audio.next().await, Ok(None));
    Ok((audio.info().clone(), bytes))
}

pub async fn a_track_plays_from_any_byte(bench: Bench) {
    if !bench.streams() {
        return;
    }
    for (track, whole) in songs(&bench).await {
        let length = u64::try_from(whole.len()).expect("a length");
        for offset in [0, 1, length / 2, length - 1, length, length + 1000] {
            let (info, rest) = played(&bench, &track.id, offset).await.expect("a track");
            assert_eq!(info.length, length);
            let at = usize::try_from(offset).expect("a place").min(whole.len());
            assert!(
                whole.get(at..) == Some(rest.as_slice()),
                "{} from {offset}",
                track.title
            );
        }
    }
}

pub async fn several_readers_listen_at_once(bench: Bench) {
    if !bench.streams() {
        return;
    }
    let songs = songs(&bench).await;
    let mut open = Vec::new();
    for _ in 0..3 {
        for (track, whole) in &songs {
            open.push((
                bench.source.open(&track.id, 0).await.expect("a track"),
                whole,
                Vec::new(),
            ));
        }
    }
    let mut playing = open.len();
    while playing > 0 {
        playing = 0;
        for (audio, _, heard) in &mut open {
            if let Some(part) = audio.next().await.expect("a part") {
                heard.extend(part);
                playing += 1;
            }
        }
    }
    assert!(open.iter().all(|(_, whole, heard)| heard == *whole));
}

pub async fn a_listener_who_leaves_ends_the_work(bench: Bench) {
    if !bench.streams() {
        return;
    }
    let songs = songs(&bench).await;
    let (track, _) = songs.first().expect("a song");
    let mut audio = bench.source.open(&track.id, 0).await.expect("a track");
    audio.next().await.expect("a part").expect("audio");
    assert_eq!(bench.provider.listeners(), 1);
    drop(audio);
    let deadline = Instant::now() + SOON;
    while bench.provider.listeners() > 0 {
        assert!(Instant::now() < deadline, "the music is still being read");
        std::future::poll_fn(|context| {
            context.waker().wake_by_ref();
            std::task::Poll::Ready(())
        })
        .await;
        std::thread::yield_now();
    }
}
