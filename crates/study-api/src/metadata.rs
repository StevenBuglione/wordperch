use serde::Deserialize;
use serde::Serialize;
use wordperch_core::db::Db;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: String,
    pub batch_id: String,
    pub series_id: String,
    pub edition_id: Option<String>,
    pub pinned_source_sha256: Option<String>,
    pub recipe: String,
    pub language: String,
    pub visibility: String,
    pub provider_profile: String,
    pub state: String,
    pub attempt: i32,
    pub completed_stages: i32,
    pub total_stages: i32,
    pub reason: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Batch {
    pub id: String,
    pub recipe: String,
    pub language: String,
    pub visibility: String,
    pub provider_profile: String,
    pub schedule_id: Option<String>,
    pub completed: usize,
    pub partial: usize,
    pub blocked: usize,
    pub pending: usize,
    pub failed: usize,
    pub cancelled: usize,
    pub jobs: Vec<Job>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Batches {
    pub batches: Vec<Batch>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminJob {
    pub id: String,
    pub series_id: String,
    pub title: String,
    pub reader: String,
    pub visibility: String,
    pub recipe: String,
    pub state: String,
    pub attempt: i32,
    pub completed_stages: i32,
    pub total_stages: i32,
    pub reason: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AdminJobs {
    pub jobs: Vec<AdminJob>,
    pub running: i64,
    pub queued: i64,
    pub failed: i64,
}

#[derive(Debug)]
pub enum Zoned<T> {
    Done(T),
    Unreadable(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Item {
    pub series_id: String,
    #[serde(default)]
    pub edition_id: Option<String>,
    #[serde(default)]
    pub pinned_source_sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Schedule {
    pub id: String,
    pub etag: String,
    pub rule: String,
    pub local_time: String,
    pub day_of_week: Option<i32>,
    pub zone_id: String,
    pub recipe: String,
    pub language: String,
    pub visibility: String,
    pub provider_profile: String,
    pub paused: bool,
    pub next_run_utc: Option<i64>,
    pub next_run_local: Option<String>,
    pub skipped_missed_count: i32,
    pub items: Vec<Item>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Update {
    pub etag: String,
    #[serde(default)]
    pub paused: Option<bool>,
    #[serde(default)]
    pub local_time: Option<String>,
    #[serde(default)]
    pub day_of_week: Option<i32>,
    #[serde(default)]
    pub zone_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Deleted {
    pub id: String,
    pub deleted: bool,
    pub active_jobs: Vec<Job>,
}

pub fn chapter_summary() -> String {
    "chapter_summary".into()
}

pub fn english() -> String {
    "en".into()
}

pub fn private() -> String {
    "private".into()
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewBatch {
    pub operation_id: String,
    pub items: Vec<Item>,
    #[serde(default = "chapter_summary")]
    pub recipe: String,
    #[serde(default = "english")]
    pub language: String,
    #[serde(default = "private")]
    pub visibility: String,
    #[serde(default)]
    pub provider_id: Option<String>,
    #[serde(default)]
    pub consent: bool,
    #[serde(default)]
    pub remote_consent: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewSchedule {
    pub items: Vec<Item>,
    pub rule: String,
    pub local_time: String,
    #[serde(default)]
    pub day_of_week: Option<i32>,
    #[serde(default)]
    pub run_at_utc: Option<i64>,
    pub zone_id: String,
    #[serde(default = "chapter_summary")]
    pub recipe: String,
    #[serde(default = "english")]
    pub language: String,
    #[serde(default = "private")]
    pub visibility: String,
    #[serde(default)]
    pub provider_id: Option<String>,
    #[serde(default)]
    pub consent: bool,
    #[serde(default)]
    pub remote_consent: bool,
}

pub trait Metadata<D: Db> {
    fn batch(db: &D::Conn, principal: &str, id: &str) -> Result<Batch, D::Failure>;
    fn batches(db: &D::Conn, principal: &str) -> Result<Batches, D::Failure>;
    fn job(db: &D::Conn, principal: &str, id: &str) -> Result<Job, D::Failure>;
    fn job_owner(db: &D::Conn, id: &str) -> Result<String, D::Failure>;
    fn cancel(db: &D::Conn, principal: &str, id: &str, now: i64) -> Result<Job, D::Failure>;
    fn retry(db: &D::Conn, principal: &str, id: &str, now: i64) -> Result<Job, D::Failure>;
    fn admin_jobs(db: &D::Conn) -> Result<AdminJobs, D::Failure>;
    fn schedule(db: &D::Conn, principal: &str, id: &str) -> Result<Zoned<Schedule>, D::Failure>;
    fn schedules(db: &D::Conn, principal: &str) -> Result<Zoned<Vec<Schedule>>, D::Failure>;
    fn update(
        db: &D::Conn,
        principal: &str,
        id: &str,
        change: &Update,
        now: i64,
    ) -> Result<Zoned<Schedule>, D::Failure>;
    fn delete(db: &D::Conn, principal: &str, id: &str) -> Result<Zoned<Deleted>, D::Failure>;
    fn no_provider(provider_id: Option<&str>) -> D::Failure;
}
