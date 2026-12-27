use std::collections::{BTreeMap, BTreeSet};

use wordperch_video_api::{
    Changes, ClipKind, Description, Entry, Failure, File, Item, Kind, MOST_ITEMS, MOST_OF_A_SOURCE, Picture, Source,
    Subtitles,
};

async fn rows(source: &dyn Source) -> Result<BTreeMap<String, String>, Failure> {
    let mut rows = BTreeMap::new();
    let mut after: Option<String> = None;
    loop {
        let page = source.catalogue(after.as_deref()).await?;
        let before = rows.len();
        rows.extend(page.rows.into_iter().map(|row| (row.id, row.revision)));
        if rows.len() > MOST_OF_A_SOURCE {
            return Err(Failure::Failed(format!("it has more than {MOST_OF_A_SOURCE} videos")));
        }
        match page.after {
            None => return Ok(rows),
            Some(next) if rows.len() == before || after.as_ref() == Some(&next) => {
                return Err(Failure::Failed("its list never ends".to_owned()));
            }
            next => after = next,
        }
    }
}

async fn files(source: &dyn Source, item: &Item) -> Result<Vec<File>, Failure> {
    let mut files = Vec::new();
    let plays = matches!(item.kind, Kind::Film | Kind::Episode) || item.clip == Some(ClipKind::Trailer);
    if !plays {
        return Ok(files);
    }
    for version in item.versions.iter().filter(|version| version.file) {
        match source.file(&item.id, &version.id).await {
            Ok(place) => files.push(File {
                version: version.id.clone(),
                place,
            }),
            Err(Failure::NotFound | Failure::NotAllowed | Failure::CannotPlay(_)) => {}
            Err(failure) => return Err(failure),
        }
    }
    Ok(files)
}

#[derive(Default)]
struct More {
    description: Option<Description>,
    pictures: Vec<Picture>,
    subtitles: Vec<Subtitles>,
}

type Told = BTreeMap<String, More>;

async fn told(source: &dyn Source, asked: &[String]) -> Result<Told, Failure> {
    let mut told = Told::new();
    for one in source.details(asked).await? {
        let id = one.id.clone();
        told.entry(id).or_default().description = Some(one);
    }
    for one in source.artwork(asked).await? {
        told.entry(one.id).or_default().pictures = one.pictures;
    }
    for one in source.subtitles(asked).await? {
        told.entry(one.id).or_default().subtitles = one.files;
    }
    Ok(told)
}

pub(crate) async fn gather(source: &dyn Source, known: &BTreeMap<String, String>) -> Result<Changes, Failure> {
    let rows = rows(source).await?;
    let changed = rows.iter().filter(|(id, revision)| known.get(*id) != Some(*revision));
    let changed: Vec<String> = changed.map(|(id, _)| id.clone()).collect();
    let mut gone: BTreeSet<String> = known.keys().filter(|id| !rows.contains_key(*id)).cloned().collect();
    let mut entries = Vec::with_capacity(changed.len());
    for asked in changed.chunks(MOST_ITEMS) {
        let items = source.items(asked).await?;
        let mut told = told(source, asked).await?;
        gone.extend(asked.iter().filter(|id| known.contains_key(*id)).cloned());
        for item in items {
            gone.remove(&item.id);
            let files = files(source, &item).await?;
            let more = told.remove(&item.id).unwrap_or_default();
            entries.push(Entry {
                item,
                files,
                description: more.description,
                pictures: more.pictures,
                subtitles: more.subtitles,
            });
        }
    }
    Ok(Changes {
        sections: source.sections().await?,
        changed: entries,
        gone: gone.into_iter().collect(),
    })
}
