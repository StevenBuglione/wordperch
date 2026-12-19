use workspace_hack as _;

#[derive(Debug, Clone, Copy, Default)]
pub struct Wired;

impl wordperch_http::Services for Wired {
    type Jobs = wordperch_jobs::Jobs;
    type Study = wordperch_study::Study;
    type StudyBundle = wordperch_study::Study;
    type StudyEnrichments = wordperch_study::Study;
    type StudyGrants = wordperch_study::Study;
    type StudyJobs = wordperch_study::Study;
    type StudyMetadata = wordperch_study::Study;
    type StudyNotes = wordperch_study::Study;
    type StudySearch = wordperch_study::Study;
}
