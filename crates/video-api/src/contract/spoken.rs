use std::fmt::Debug;
use std::ops::Deref;

use wordperch_core::db::Db;

use super::shelf::{Bench, Lab, film, playing};
use super::{FILES, READER};
use crate::{FilePlace, Subtitles};

fn spoken(version: &str, language: Option<&str>, name: Option<&str>) -> Subtitles {
    Subtitles {
        version: version.to_owned(),
        place: FilePlace {
            folder: "folder".to_owned(),
            path: format!("tide.{}.srt", language.unwrap_or("words")),
            stamp: "4:5:6".to_owned(),
        },
        language: language.map(str::to_owned),
        name: name.map(str::to_owned),
        forced: name.is_none(),
        sounds: name.is_some(),
    }
}

pub fn subtitles_belong_to_one_copy_and_go_with_it<D: Db, V: Lab<D>>(tx: &D::Tx<'_>) -> Result<(), String>
where
    D::Failure: Debug,
    for<'c> D::Tx<'c>: Deref<Target = D::Conn>,
{
    let bench = Bench::<D, V>::new(tx);
    bench.begin(FILES, &[READER])?;
    let said = |subtitles: &[Subtitles]| {
        let mut entry = playing(film("f", "Tide", 2020, &[]));
        entry.subtitles = subtitles.to_vec();
        entry
    };
    let (swedish, english) = (
        spoken("file", Some("sv"), None),
        spoken("file", Some("en"), Some("Commentary")),
    );
    let (unnamed, elsewhere) = (spoken("file", None, None), spoken("other", Some("fr"), None));
    let all = [swedish.clone(), english.clone(), unnamed.clone(), elsewhere];
    bench.change(FILES, vec![said(&all)], &[])?;
    assert_eq!(
        bench.subtitles("f", "file")?,
        [swedish, english.clone(), unnamed],
        "in the order the plugin gave them"
    );
    assert!(bench.subtitles("f", "other")?.is_empty(), "a copy it doesn't have");
    bench.change(FILES, vec![said(std::slice::from_ref(&english))], &[])?;
    assert_eq!(bench.subtitles("f", "file")?, [english]);
    bench.change(FILES, Vec::new(), &["f"])?;
    assert!(bench.subtitles("f", "file")?.is_empty(), "gone with the film");
    Ok(())
}
