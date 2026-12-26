use std::collections::{BTreeMap, BTreeSet};

use wordperch_video_api::{Changes, ClipKind, Entry, Failure, File, Item, MOST_ITEMS, MOST_OF_A_SOURCE, Source};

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
    if item.clip != Some(ClipKind::Trailer) {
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

pub(crate) async fn gather(source: &dyn Source, known: &BTreeMap<String, String>) -> Result<Changes, Failure> {
    let rows = rows(source).await?;
    let changed = rows.iter().filter(|(id, revision)| known.get(*id) != Some(*revision));
    let changed: Vec<String> = changed.map(|(id, _)| id.clone()).collect();
    let mut gone: BTreeSet<String> = known.keys().filter(|id| !rows.contains_key(*id)).cloned().collect();
    let mut entries = Vec::with_capacity(changed.len());
    for asked in changed.chunks(MOST_ITEMS) {
        let items = source.items(asked).await?;
        gone.extend(asked.iter().filter(|id| known.contains_key(*id)).cloned());
        for item in items {
            gone.remove(&item.id);
            let files = files(source, &item).await?;
            entries.push(Entry { item, files });
        }
    }
    Ok(Changes {
        changed: entries,
        gone: gone.into_iter().collect(),
    })
}
