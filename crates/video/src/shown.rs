use rusqlite::types::Value;
use wordperch_store::{Error, Result};
use wordperch_video_api::Viewer;

pub(crate) const SUITS: &str = "(?3 IS NULL OR ?3 > COALESCE(
        (SELECT max(o.minimum_age) FROM screen_copies s JOIN video_items o ON o.source=s.source AND o.item=s.item
         WHERE s.work=r.id), CASE WHEN ?4 THEN 0 ELSE 255 END))
    AND NOT (?5 AND EXISTS(SELECT 1 FROM watch_off_tv h WHERE h.principal_id=?1 AND h.work=r.id))";

pub(crate) const MAY_WATCH: &str = "EXISTS(SELECT 1 FROM screen_works l
        JOIN screen_copies c ON c.work=l.id
        JOIN video_items i ON i.source=c.source AND i.item=c.item
        JOIN video_versions v ON v.source=c.source AND v.item=c.item
        WHERE (l.id=r.id OR l.parent IN (SELECT s.id FROM screen_works s WHERE s.parent=r.id))
            AND c.source IN (SELECT value FROM json_each(?2))
            AND EXISTS(SELECT 1 FROM video_access a
                WHERE a.principal_id=?1 AND a.source=i.source AND a.section IN ('', i.section)))";

pub(crate) const OPEN_COPIES: &str = "FROM screen_copies c
    JOIN video_items i ON i.source=c.source AND i.item=c.item
    LEFT JOIN video_items p ON p.source=i.source AND p.item=i.parent
    LEFT JOIN video_items g ON g.source=p.source AND g.item=p.parent
    WHERE c.work=?6 AND c.source IN (SELECT value FROM json_each(?2))
        AND EXISTS(SELECT 1 FROM video_access a
            WHERE a.principal_id=?1 AND a.source=i.source AND a.section IN ('', i.section))
        AND (?3 IS NULL OR ?3 > COALESCE(i.minimum_age, p.minimum_age, g.minimum_age,
            CASE WHEN ?4 THEN 0 ELSE 255 END))";

pub(crate) fn asked(viewer: Viewer<'_>, more: impl IntoIterator<Item = Value>) -> Result<Vec<Value>> {
    let sources =
        serde_json::to_string(viewer.sources).map_err(|_| Error::Internal("the video sources could not be named"))?;
    let mut values = vec![
        viewer.reader.to_owned().into(),
        sources.into(),
        viewer.ages.map(|ages| i64::from(ages.below)).into(),
        i64::from(viewer.ages.is_none_or(|ages| ages.unknown)).into(),
        i64::from(viewer.shared).into(),
    ];
    values.extend(more);
    Ok(values)
}

pub(crate) fn text(value: &str) -> Value {
    Value::from(value.to_owned())
}
