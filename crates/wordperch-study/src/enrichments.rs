//! Metadata a book's readers add to an edition (Kotlin `metadata/EnrichmentOverlays.kt`): each field's revisions, the
//! reader's own (`private`) and everyone's (`shared`, kept by curators). Reading shows a field only once the reader's
//! confirmed reading covers what it was made from; a reader's edit publishes a protected revision; a bundle exports a
//! field set and imports one, checking every quote against the edition's own text.

use std::cell::OnceCell;
use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension as _, Row, params};
use serde::{Deserialize, Serialize};
use wordperch_accounts::{Error, Result};
use wordperch_domain::kotlin;
use wordperch_domain::reading::reach::ConfirmedReach;

use crate::grants::is_curator;

/// `EnrichmentField`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Field {
    pub field_key: String,
    pub audience: String,
    pub revision: i32,
    pub origin: String,
    pub value_text: String,
    pub quote: String,
    pub quote_href: String,
    pub quote_start: i32,
    pub quote_end: i32,
    pub max_input_spine_index: i32,
    pub max_input_href: String,
    pub max_input_end_utf16: i32,
    pub language: String,
    pub recipe: String,
    pub provider_profile: String,
    pub protected: bool,
    pub review_state: String,
    pub pending_candidate_revision: Option<i32>,
    pub created_at: i64,
}

/// `EnrichmentProjection`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Projection {
    pub edition_id: String,
    pub fields: Vec<Field>,
}

/// `EnrichmentEditRequest`, stored as Kotlin's `Json.encodeToString` writes it: a default value is left out.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Edit {
    #[serde(default = "private", skip_serializing_if = "is_private")]
    pub audience: String,
    pub expected_revision: i32,
    pub operation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protected: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accept_candidate_revision: Option<i32>,
}

fn private() -> String {
    "private".into()
}

fn is_private(audience: &String) -> bool {
    audience == "private"
}

/// `fieldKeyFormat`: `[a-z0-9_./-]{3,160}`.
pub(crate) fn valid_key(key: &str) -> bool {
    (3..=160).contains(&key.len())
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'.' | b'/' | b'-'))
}

const COLUMNS: &str = "revision, origin, value_text, quote, quote_href, quote_start, quote_end,
    max_input_spine_index, max_input_href, max_input_end_utf16, language, recipe, provider_profile, protected,
    review_state, created_at";

/// A row read with [`COLUMNS`] from `at`.
fn field(r: &Row<'_>, at: usize, key: String, audience: String) -> rusqlite::Result<Field> {
    Ok(Field {
        field_key: key,
        audience,
        revision: r.get(at)?,
        origin: r.get(at + 1)?,
        value_text: r.get(at + 2)?,
        quote: r.get(at + 3)?,
        quote_href: r.get(at + 4)?,
        quote_start: r.get(at + 5)?,
        quote_end: r.get(at + 6)?,
        max_input_spine_index: r.get(at + 7)?,
        max_input_href: r.get(at + 8)?,
        max_input_end_utf16: r.get(at + 9)?,
        language: r.get(at + 10)?,
        recipe: r.get(at + 11)?,
        provider_profile: r.get(at + 12)?,
        protected: r.get::<_, i64>(at + 13)? == 1,
        review_state: r.get(at + 14)?,
        pending_candidate_revision: None,
        created_at: r.get(at + 15)?,
    })
}

/// One field's revision, by `extra` (`AND review_state='published' ORDER BY revision DESC LIMIT 1`, or a revision).
fn revision_row(
    db: &Connection,
    scope: (&str, &str, &str, &str),
    extra: &str,
    revision: Option<i32>,
) -> Result<Option<Field>> {
    let (edition, audience, owner, key) = scope;
    let sql = format!(
        "SELECT {COLUMNS} FROM enrichment_field_revision
        WHERE edition_id=? AND audience=? AND owner_principal_id=? AND field_key=? {extra}"
    );
    let read = |r: &Row<'_>| field(r, 0, key.to_owned(), audience.to_owned());
    Ok(match revision {
        Some(n) => db
            .query_row(&sql, params![edition, audience, owner, key, n], read)
            .optional()?,
        None => db
            .query_row(&sql, params![edition, audience, owner, key], read)
            .optional()?,
    })
}

/// `latestPublishedRow`.
pub(crate) fn latest(db: &Connection, scope: (&str, &str, &str, &str)) -> Result<Option<Field>> {
    latest_published(db, scope)
}

fn latest_published(db: &Connection, scope: (&str, &str, &str, &str)) -> Result<Option<Field>> {
    revision_row(
        db,
        scope,
        "AND review_state='published' ORDER BY revision DESC LIMIT 1",
        None,
    )
}

/// The reader's confirmed reach, read once and only if a field needs it (`confirmedPrefix`).
struct Reach<'a> {
    db: &'a Connection,
    principal: &'a str,
    edition: &'a str,
    read: OnceCell<ConfirmedReach>,
}

impl Reach<'_> {
    /// `coversInputScope`.
    fn covers(&self, href: &str, end: i32) -> Result<bool> {
        if href.is_empty() || end <= 0 {
            return Ok(true);
        }
        if self.read.get().is_none() {
            let reach = wordperch_reading::evidence::confirmed_reach(self.db, self.principal, self.edition)?;
            let _ = self.read.set(reach);
        }
        Ok(self.read.get().is_some_and(|r| r.prefix(href) >= end))
    }
}

/// `readEnrichments`: for each field and audience, its latest published revision the reader has read far enough
/// for, with any newer candidate they have also read far enough for. A curator's full export reveals them all.
pub fn read(db: &Connection, principal: &str, edition: &str, reveal_all: bool) -> Result<Projection> {
    let rows: Vec<Field> = db
        .prepare(&format!(
            "SELECT audience, field_key, {COLUMNS} FROM enrichment_field_revision
            WHERE edition_id=? AND (audience='shared' OR (audience='private' AND owner_principal_id=?))
            ORDER BY audience, field_key, revision DESC"
        ))?
        .query_map([edition, principal], |r| field(r, 2, r.get(1)?, r.get(0)?))?
        .collect::<rusqlite::Result<_>>()?;
    let mut order: Vec<(String, String)> = Vec::new();
    let mut groups: HashMap<(String, String), Vec<Field>> = HashMap::new();
    for row in rows {
        let key = (row.audience.clone(), row.field_key.clone());
        if !groups.contains_key(&key) {
            order.push(key.clone());
        }
        groups.entry(key).or_default().push(row);
    }
    let reach = Reach {
        db,
        principal,
        edition,
        read: OnceCell::new(),
    };
    let mut visible = Vec::new();
    for key in &order {
        let revisions = &groups[key];
        let Some(active) = revisions.iter().find(|f| f.review_state == "published") else {
            continue;
        };
        if !reveal_all && !reach.covers(&active.max_input_href, active.max_input_end_utf16)? {
            continue;
        }
        let candidate = match revisions
            .iter()
            .find(|f| f.review_state == "candidate" && f.revision > active.revision)
        {
            Some(c) if reveal_all || reach.covers(&c.max_input_href, c.max_input_end_utf16)? => Some(c.revision),
            _ => None,
        };
        let mut shown = active.clone();
        shown.pending_candidate_revision = candidate;
        visible.push(shown);
    }
    visible.sort_by(|a, b| {
        a.max_input_spine_index
            .cmp(&b.max_input_spine_index)
            .then_with(|| kotlin::compare(&a.field_key, &b.field_key))
            .then_with(|| kotlin::compare(&a.audience, &b.audience))
    });
    Ok(Projection {
        edition_id: edition.to_owned(),
        fields: visible,
    })
}

/// What a new revision says, beside its field and audience.
struct Publish<'a> {
    source: &'a Field,
    origin: &'a str,
    value_text: &'a str,
    provider_profile: &'a str,
    protected: bool,
    operation: Option<(&'a str, &'a str)>,
}

/// `publishEnrichmentRevision`: the next revision of the field. A model's or an import's change to a field a person
/// protected waits as a candidate instead.
fn publish(
    db: &Connection,
    scope: (&str, &str, &str, &str),
    editor: &str,
    new: &Publish<'_>,
    now: i64,
) -> Result<Field> {
    let (edition, audience, owner, key) = scope;
    let active = latest_published(db, scope)?;
    let max: i32 = db.query_row(
        "SELECT coalesce(max(revision), 0) FROM enrichment_field_revision
        WHERE edition_id=? AND audience=? AND owner_principal_id=? AND field_key=?",
        [edition, audience, owner, key],
        |r| r.get(0),
    )?;
    let candidate = active.is_some_and(|a| a.protected) && matches!(new.origin, "generated" | "imported");
    let review_state = if candidate { "candidate" } else { "published" };
    let protected = !candidate && new.protected;
    let s = new.source;
    db.execute(
        "INSERT INTO enrichment_field_revision(
            id, edition_id, audience, owner_principal_id, field_key, revision, origin,
            value_text, quote, quote_href, quote_start, quote_end,
            max_input_spine_index, max_input_href, max_input_end_utf16,
            language, recipe, provider_profile, protected, review_state,
            editor_principal_id, operation_id, request_json, created_at
        ) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
        params![
            wordperch_accounts::uuid()?,
            edition,
            audience,
            owner,
            key,
            max + 1,
            new.origin,
            new.value_text,
            s.quote,
            s.quote_href,
            s.quote_start,
            s.quote_end,
            s.max_input_spine_index,
            s.max_input_href,
            s.max_input_end_utf16,
            s.language,
            s.recipe,
            new.provider_profile,
            i32::from(protected),
            review_state,
            editor,
            new.operation.map(|o| o.0),
            new.operation.map(|o| o.1),
            now
        ],
    )?;
    Ok(Field {
        field_key: key.to_owned(),
        audience: audience.to_owned(),
        revision: max + 1,
        origin: new.origin.to_owned(),
        value_text: new.value_text.to_owned(),
        provider_profile: new.provider_profile.to_owned(),
        protected,
        review_state: review_state.to_owned(),
        pending_candidate_revision: None,
        created_at: now,
        ..s.clone()
    })
}

/// `editEnrichmentField`: the reader's own text for a field, or a candidate they accept, over the revision they saw.
/// The same operation again answers the revision it made; with another request it is `operation_reused`.
pub fn edit(db: &Connection, principal: &str, edition: &str, key: &str, edit: &Edit, now: i64) -> Result<Field> {
    let invalid = || Error::Failure("invalid_enrichment_edit");
    if !valid_key(key) || !matches!(edit.audience.as_str(), "private" | "shared") {
        return Err(invalid());
    }
    let shared = edit.audience == "shared";
    if shared && !is_curator(db, principal)? {
        return Err(Error::Failure("curator_grant_required"));
    }
    let owner = if shared { "" } else { principal };
    let scope = (edition, edit.audience.as_str(), owner, key);
    let serialized = serde_json::to_string(edit).map_err(|_| Error::Internal("an edit didn't write"))?;
    let replay = db
        .query_row(
            &format!(
                "SELECT request_json, {COLUMNS} FROM enrichment_field_revision
                WHERE edition_id=? AND audience=? AND owner_principal_id=? AND field_key=? AND operation_id=?"
            ),
            params![edition, edit.audience, owner, key, edit.operation_id],
            |r| {
                Ok((
                    r.get::<_, Option<String>>(0)?,
                    field(r, 1, key.to_owned(), edit.audience.clone())?,
                ))
            },
        )
        .optional()?;
    if let Some((request, made)) = replay {
        if request.as_deref() != Some(serialized.as_str()) {
            return Err(Error::Failure("operation_reused"));
        }
        return Ok(made);
    }
    let active = latest_published(db, scope)?.ok_or(Error::Failure("enrichment_not_found"))?;
    if active.revision != edit.expected_revision {
        return Err(Error::Failure("enrichment_conflict"));
    }
    let operation = Some((edit.operation_id.as_str(), serialized.as_str()));
    if let Some(wanted) = edit.accept_candidate_revision {
        let candidate =
            revision_row(db, scope, "AND revision=?", Some(wanted))?.ok_or(Error::Failure("enrichment_not_found"))?;
        if candidate.review_state != "candidate" {
            return Err(invalid());
        }
        let new = Publish {
            source: &candidate,
            origin: &candidate.origin,
            value_text: &candidate.value_text,
            provider_profile: &candidate.provider_profile,
            protected: edit.protected.unwrap_or(false),
            operation,
        };
        return publish(db, scope, principal, &new, now);
    }
    let text = edit
        .value_text
        .as_deref()
        .map_or(active.value_text.as_str(), kotlin::trim);
    if !(1..=2000).contains(&kotlin::utf16_len(text)) || text.chars().any(kotlin::is_iso_control) {
        return Err(invalid());
    }
    let new = Publish {
        source: &active,
        origin: "human",
        value_text: text,
        provider_profile: "",
        protected: edit.protected.unwrap_or(true),
        operation,
    };
    publish(db, scope, principal, &new, now)
}

/// `MetadataExportRequest`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Export {
    pub edition_id: String,
    #[serde(default = "filtered")]
    pub mode: String,
    #[serde(default = "private")]
    pub audience: String,
    #[serde(default)]
    pub reveal_spoilers: bool,
}

fn filtered() -> String {
    "filtered".into()
}

/// `PortableEnrichmentField`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Portable {
    pub field_key: String,
    pub origin: String,
    pub value_text: String,
    pub quote: String,
    pub quote_href: String,
    pub quote_start: i32,
    pub quote_end: i32,
    pub max_input_spine_index: i32,
    pub max_input_href: String,
    pub max_input_end_utf16: i32,
    pub language: String,
    pub recipe: String,
    pub protected: bool,
}

/// The one format a bundle is written in.
pub const BUNDLE_FORMAT: &str = "wordperch-metadata-bundle-v1";

/// `PortableMetadataManifest`; its `format` is left out where it is the default, as Kotlin writes it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    #[serde(default = "bundle_format", skip_serializing_if = "is_bundle_format")]
    pub format: String,
    pub mode: String,
    pub source_sha256: String,
    pub text_version: String,
    pub fields: Vec<Portable>,
}

fn bundle_format() -> String {
    BUNDLE_FORMAT.into()
}

fn is_bundle_format(format: &String) -> bool {
    format == BUNDLE_FORMAT
}

/// `exportEnrichmentBundle`: the fields of one audience as a ZIP holding `manifest.json`. A full export reveals what
/// the reader hasn't read yet, so it needs their consent, and a curator for the shared fields.
pub fn export(db: &Connection, principal: &str, request: &Export) -> Result<Vec<u8>> {
    let invalid = || Error::Failure("invalid_enrichment_export");
    let full = match request.mode.as_str() {
        "filtered" => false,
        "curated-full" => true,
        _ => return Err(invalid()),
    };
    if !matches!(request.audience.as_str(), "private" | "shared") {
        return Err(invalid());
    }
    if full && !request.reveal_spoilers {
        return Err(Error::Failure("spoiler_consent_required"));
    }
    if full && request.audience == "shared" && !is_curator(db, principal)? {
        return Err(Error::Failure("curator_grant_required"));
    }
    let (source_sha256, text_version): (String, String) = db
        .query_row(
            "SELECT source_sha256, text_version FROM reading_edition WHERE id=?",
            [&request.edition_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or(Error::Failure("book_not_found"))?;
    let fields = read(db, principal, &request.edition_id, full)?
        .fields
        .into_iter()
        .filter(|f| f.audience == request.audience)
        .map(|f| Portable {
            field_key: f.field_key,
            origin: f.origin,
            value_text: f.value_text,
            quote: f.quote,
            quote_href: f.quote_href,
            quote_start: f.quote_start,
            quote_end: f.quote_end,
            max_input_spine_index: f.max_input_spine_index,
            max_input_href: f.max_input_href,
            max_input_end_utf16: f.max_input_end_utf16,
            language: f.language,
            recipe: f.recipe,
            protected: f.protected,
        })
        .collect();
    let manifest = Manifest {
        format: bundle_format(),
        mode: request.mode.clone(),
        source_sha256,
        text_version,
        fields,
    };
    let json = serde_json::to_vec(&manifest).map_err(|_| Error::Internal("a manifest didn't write"))?;
    wordperch_reading::zip::write(&[("manifest.json".to_owned(), json)], 0)
        .map_err(|_| Error::Internal("a bundle didn't fit in a ZIP"))
}

/// An imported field's revision, as `importEnrichmentBundle` publishes it.
pub(crate) fn publish_imported(
    db: &Connection,
    scope: (&str, &str, &str, &str),
    editor: &str,
    incoming: &Portable,
    protected: bool,
    now: i64,
) -> Result<Field> {
    let source = Field {
        field_key: incoming.field_key.clone(),
        audience: scope.1.to_owned(),
        revision: 0,
        origin: "imported".into(),
        value_text: incoming.value_text.clone(),
        quote: incoming.quote.clone(),
        quote_href: incoming.quote_href.clone(),
        quote_start: incoming.quote_start,
        quote_end: incoming.quote_end,
        max_input_spine_index: incoming.max_input_spine_index,
        max_input_href: incoming.max_input_href.clone(),
        max_input_end_utf16: incoming.max_input_end_utf16,
        language: incoming.language.clone(),
        recipe: incoming.recipe.clone(),
        provider_profile: String::new(),
        protected,
        review_state: String::new(),
        pending_candidate_revision: None,
        created_at: now,
    };
    let new = Publish {
        source: &source,
        origin: "imported",
        value_text: &incoming.value_text,
        provider_profile: "",
        protected,
        operation: None,
    };
    publish(db, scope, editor, &new, now)
}

pub use crate::bundle::{Imported, Summary, import};
