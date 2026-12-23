use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use wordperch_music_api::contract::{Bench, Provider, Trouble};
use wordperch_music_api::{Failure, Source as _, View, music_contract};

use super::{Home, home, open_inside, shelf, wav};

struct OwnFiles {
    home: Home,
    songs: PathBuf,
}

impl Provider for OwnFiles {
    fn suffers(&self, trouble: Trouble) -> bool {
        let root = self.home.root();
        match trouble {
            Trouble::SignedOut | Trouble::Busy => false,
            Trouble::Down => fs::rename(&root, root.with_extension("away")).is_ok(),
            Trouble::MusicGone => {
                let back = fs::rename(root.with_extension("away"), &root).is_ok();
                back && fs::remove_dir_all(root.join("Quiet/harbour")).is_ok()
            }
        }
    }

    fn listeners(&self) -> usize {
        open_inside(&self.songs)
    }
}

async fn bench() -> (Bench, ()) {
    let home = home();
    shelf(&home);
    home.choose("Quiet").unwrap();
    let home = tokio::task::spawn_blocking(move || (home.scan(), home)).await;
    let (report, home) = home.unwrap();
    assert_eq!((report.found, report.read, report.remaining), (3, 3, 0));
    let bench = Bench {
        source: Arc::new(home.source()),
        provider: Arc::new(OwnFiles {
            songs: fs::canonicalize(home.root()).unwrap(),
            home,
        }),
    };
    (bench, ())
}

music_contract!(bench);

#[tokio::test]
async fn a_file_swapped_since_the_scan_is_never_sent() {
    let home = home();
    shelf(&home);
    home.choose("Quiet").unwrap();
    home.scan();
    let source = home.source();
    let tracks = home.items(View::Tracks).await;
    let tide = tracks.iter().find(|item| item.title == "Tide").unwrap();
    let path = home.root().join("Quiet/harbour/tide.wav");
    let secret = home.dir.path().join("secret.wav");
    fs::write(&secret, "private").unwrap();

    fs::write(&path, "not a song").unwrap();
    assert_eq!(source.open(&tide.id, 0).await.err(), Some(Failure::Busy(Some(60))));
    fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(&secret, &path).unwrap();
    assert_eq!(source.open(&tide.id, 0).await.err(), Some(Failure::NotFound));
    fs::remove_file(&path).unwrap();
    fs::hard_link(&secret, &path).unwrap();
    assert_eq!(source.open(&tide.id, 0).await.err(), Some(Failure::NotFound));

    fs::rename(home.root().join("Quiet/harbour"), home.dir.path().join("moved")).unwrap();
    fs::remove_file(home.dir.path().join("moved/tide.wav")).unwrap();
    fs::write(home.dir.path().join("moved/tide.wav"), wav(&super::SONGS[0])).unwrap();
    std::os::unix::fs::symlink(home.dir.path().join("moved"), home.root().join("Quiet/harbour")).unwrap();
    for track in &tracks {
        assert_eq!(source.open(&track.id, 0).await.err(), Some(Failure::NotFound));
        assert_eq!(source.artwork(&track.id, 300).await.unwrap(), None);
    }
}

#[tokio::test]
async fn a_folder_taken_away_takes_its_songs_along() {
    let home = home();
    shelf(&home);
    let id = home.choose("Quiet").unwrap();
    home.scan();
    let track = home.items(View::Tracks).await.remove(0);
    assert!(home.store.write(|tx| crate::index::remove(tx, &id)).unwrap());
    assert_eq!(home.source().open(&track.id, 0).await.err(), Some(Failure::NotFound));
    for view in [View::Tracks, View::Albums, View::Playlists] {
        assert_eq!(home.items(view).await, []);
    }
    assert!(home.root().join("Quiet/harbour/tide.wav").exists());
}
