use super::{ARTIST, Bench, GENRE, YEAR};
use crate::{Command, Control, Extra, Failure, Kind, LARGEST_PICTURE, LONGEST_ID, Now, PictureType, Repeat, View};

async fn now(bench: &Bench, place: Option<&str>) -> Now {
    bench.source.now(place).await.expect("what is playing")
}

async fn control(bench: &Bench, command: Command, place: Option<&str>) {
    bench.source.control(&command, place).await.expect("done");
}

const COMMANDS: [Command; 7] = [
    Command::Next,
    Command::Previous,
    Command::Seek(90),
    Command::Volume(35),
    Command::Repeat(Repeat::All),
    Command::Shuffle(true),
    Command::Pause,
];

fn showing(command: &Command, now: &Now) -> bool {
    match command {
        Command::Seek(seconds) => now.position_seconds == Some(*seconds),
        Command::Volume(percent) => now.volume == Some(*percent),
        Command::Repeat(repeat) => now.repeat == Some(*repeat),
        Command::Shuffle(on) => now.shuffle == Some(*on),
        Command::Pause => !now.playing,
        Command::Play(_) | Command::Resume | Command::Next | Command::Previous => now.playing,
    }
}

pub async fn a_player_plays_and_pauses(bench: Bench) {
    if !bench.controls() {
        return;
    }
    let (item, place) = (bench.one().await, bench.place().await);
    let place = place.as_deref();
    assert!(!now(&bench, place).await.playing);
    control(&bench, Command::Play(item.id.clone()), place).await;
    let started = now(&bench, place).await;
    assert!(started.playing);
    assert_eq!(started.item.map(|playing| playing.id), Some(item.id));
    control(&bench, Command::Pause, place).await;
    assert!(!now(&bench, place).await.playing);
    control(&bench, Command::Resume, place).await;
    assert!(now(&bench, place).await.playing);
}

pub async fn a_player_does_only_what_it_names(bench: Bench) {
    if !bench.controls() {
        return;
    }
    let (item, place) = (bench.one().await, bench.place().await);
    let place = place.as_deref();
    let can = bench.source.capabilities();
    assert!(can.does(Control::Play) && can.does(Control::Pause));
    control(&bench, Command::Play(item.id), place).await;
    for command in COMMANDS {
        if can.does(command.needs()) {
            control(&bench, command.clone(), place).await;
            let now = now(&bench, place).await;
            assert!(showing(&command, &now), "{command:?} {now:?}");
        } else {
            let asked = bench.provider.asked();
            let refused = bench.source.control(&command, place).await;
            assert_eq!(refused, Err(Failure::NotSupported), "{command:?}");
            assert_eq!(bench.provider.asked(), asked, "{command:?}");
        }
    }
}

pub async fn a_cover_is_a_picture_of_what_was_asked(bench: Bench) {
    if !bench.source.capabilities().has(Extra::Artwork) {
        return;
    }
    for item in bench.listed().await {
        for size in [0, 64, 600, u32::MAX] {
            let picture = bench.source.artwork(&item.id, size).await.expect("an answer");
            let picture = picture.expect("a cover");
            assert!(picture.bytes.len() <= LARGEST_PICTURE);
            assert_eq!(PictureType::of(&picture.bytes), Some(picture.kind));
        }
    }
    for id in ["", "../../etc/passwd", &"a".repeat(LONGEST_ID + 1)] {
        assert_eq!(bench.source.artwork(id, 300).await, Err(Failure::NotFound), "{id}");
    }
}

pub async fn details_say_who_plays_and_how_long(bench: Bench) {
    if !bench.source.capabilities().has(Extra::Metadata) {
        return;
    }
    let items = bench.listed().await;
    let mut ids: Vec<String> = items.iter().map(|item| item.id.clone()).collect();
    ids.extend(["nothing".to_owned(), "../../etc/passwd".to_owned()]);
    let details = bench.source.describe(&ids).await.expect("details");
    assert!(details.iter().all(|one| items.iter().any(|item| item.id == one.id)));
    for item in &items {
        let one = details.iter().find(|one| one.id == item.id).expect("its details");
        assert_eq!(one.artist.as_deref(), Some(ARTIST), "{item:?}");
        let seconds = if item.kind == Kind::Track { 3 } else { 9 };
        assert_eq!(one.seconds, Some(seconds), "{item:?}");
        if item.kind != Kind::Playlist {
            assert_eq!((one.year, one.genre.as_deref()), (Some(YEAR), Some(GENRE)), "{item:?}");
        }
        if item.kind == Kind::Track {
            assert!(one.track.is_some(), "{one:?}");
        }
    }
    assert_eq!(bench.source.describe(&[]).await, Ok(Vec::new()));
}

pub async fn choosing_a_place_starts_nothing(bench: Bench) {
    if !bench.source.capabilities().has(Extra::Destinations) {
        return;
    }
    let places = bench.source.destinations().await.expect("places to play");
    assert_ne!(places, []);
    for place in &places {
        assert!(!place.name.is_empty() && !place.in_use, "{place:?}");
        bench.source.choose(&place.id).await.expect("chosen");
        assert!(!bench.provider.plays_at(&place.id), "{place:?}");
    }
    let item = bench.one().await;
    let first = places.first().expect("a place");
    control(&bench, Command::Play(item.id), Some(&first.id)).await;
    let playing = bench.source.destinations().await.expect("places to play");
    for place in &playing {
        assert_eq!(place.in_use, place.id == first.id, "{place:?}");
        assert_eq!(bench.provider.plays_at(&place.id), place.in_use);
    }
}

pub async fn music_never_moves_when_its_place_disappears(bench: Bench) {
    if !bench.source.capabilities().has(Extra::Destinations) {
        return;
    }
    let places = bench.source.destinations().await.expect("places to play");
    let item = bench.one().await;
    let lost = places.first().expect("a place").id.clone();
    control(&bench, Command::Play(item.id.clone()), Some(&lost)).await;
    bench.provider.loses(&lost);
    let left = bench.source.destinations().await.expect("places to play");
    assert!(left.iter().all(|place| place.id != lost), "{left:?}");
    let place = Some(lost.as_str());
    assert_eq!(bench.source.now(place).await, Err(Failure::DestinationGone));
    assert_eq!(bench.source.choose(&lost).await, Err(Failure::DestinationGone));
    for command in [Command::Play(item.id.clone()), Command::Resume, Command::Pause] {
        let refused = bench.source.control(&command, place).await;
        assert_eq!(refused, Err(Failure::DestinationGone), "{command:?}");
    }
    let nowhere = bench.source.control(&Command::Play(item.id), None).await;
    assert_eq!(nowhere, Err(Failure::DestinationGone));
    assert!(left.iter().all(|place| !bench.provider.plays_at(&place.id)));
}

pub async fn what_is_not_declared_is_refused_without_asking(bench: Bench) {
    let (can, item) = (bench.source.capabilities(), bench.one().await);
    let source = &bench.source;
    let asked = bench.provider.asked();
    let mut refused = Vec::new();
    if !can.streams() {
        refused.push(source.open(&item.id, 0).await.map(drop));
    }
    if !can.has(Extra::Artwork) {
        refused.push(source.artwork(&item.id, 300).await.map(drop));
    }
    if !can.has(Extra::Metadata) {
        refused.push(source.describe(std::slice::from_ref(&item.id)).await.map(drop));
    }
    if !bench.controls() {
        refused.push(source.control(&Command::Play(item.id.clone()), None).await);
        refused.push(source.now(None).await.map(drop));
    }
    if !can.has(Extra::Destinations) {
        refused.push(source.destinations().await.map(drop));
        refused.push(source.choose("study").await);
    }
    for view in [
        View::Albums,
        View::Playlists,
        View::Tracks,
        View::Search("tide".to_owned()),
    ] {
        if !can.offers(&view) {
            refused.push(source.browse(&view, None, 10).await.map(drop));
        }
    }
    assert!(
        refused.iter().all(|one| *one == Err(Failure::NotSupported)),
        "{refused:?}"
    );
    assert_eq!(bench.provider.asked(), asked);
}
