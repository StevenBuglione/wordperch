use wordperch_manager_api::{Change, Outcome};

use super::Checked;
use crate::install::note;
use crate::{Host, Installer};

const MEGABYTE: u64 = 1024 * 1024;

impl<H: Host> Installer<H> {
    pub(super) fn planned_takeover(&self, checked: &Checked) -> Change {
        let Checked {
            bundle,
            old,
            carried,
            survey,
        } = checked;
        let to = bundle.manifest.release(bundle.is_local());
        let mut change = self.change(Outcome::Planned, Some(to.clone()));
        let size = survey.bytes.div_ceil(MEGABYTE);
        change.plan = vec![
            format!(
                "Unpack {} into {}. Its programs start on this computer",
                to.words(),
                self.place.shown()
            ),
            format!(
                "Copy {} files ({size} MB) from {} while {} keeps running",
                survey.files,
                old.folder.display(),
                old.release.words()
            ),
            format!("Carry over these settings: {}", carried.names().join(", ")),
            "Try the new version on a second copy, which reaches nothing outside this computer".to_owned(),
            "Stop the old server, copy what changed since, and back that up".to_owned(),
            format!("Start the new server on the same port, {}", old.port),
            "Check that readers, devices, books, places and plugins are all there".to_owned(),
            "Keep the old server from starting, and leave its folder as it is".to_owned(),
        ];
        if old.timer {
            change
                .plan
                .push("Turn off the old nightly backup. The new server makes its own".to_owned());
        }
        change.plan.push(if old.reached {
            "Check that the secure address reaches the new server".to_owned()
        } else {
            "Leave the secure address alone. It isn't set or doesn't answer from here".to_owned()
        });
        if !carried.left.is_empty() {
            change.notes.push(note(
                format!("These settings aren't carried over: {}.", carried.left.join(", ")),
                None,
                false,
            ));
        }
        change.notes.push(note(
            "If any step fails, the old server runs again with its data.",
            Some("wordperch takeover --go-back"),
            false,
        ));
        change.from = Some(old.release.clone());
        change
    }
}
