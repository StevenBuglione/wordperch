use std::path::Path;

use crate::{AUTOMATIC_FILE, REQUEST_FILE, Refusal, Request, STATE_FILE, Updates};

const OFFERED: &str = r#"{"format":1,"source":true,"offer":{"release":"0.2.0-5-aaaaaaaaaaaa","version":"0.2.0","whatsNew":[],"failed":false}}"#;

pub fn without_a_manager_nothing_can_be_asked<T: Updates>() {
    let updates = T::open(None);
    assert!(!updates.view().available);
    assert_eq!(updates.look(), Err(Refusal::Unavailable));
    assert_eq!(updates.update("0.2.0", false), Err(Refusal::Unavailable));
    assert_eq!(updates.go_back("0.1.0"), Err(Refusal::Unavailable));
    assert_eq!(updates.choose(false), Err(Refusal::Unavailable));
}

pub fn only_the_offered_version_can_be_asked_for<T: Updates>(folder: &Path) -> Result<(), String> {
    std::fs::write(folder.join(STATE_FILE), OFFERED).map_err(|error| error.to_string())?;
    let updates = T::open(Some(folder.to_owned()));
    for other in ["0.3.0", "0.2.0-5-aaaaaaaaaaaa", "/tmp/bundle.tar", ""] {
        assert_eq!(updates.update(other, false), Err(Refusal::VersionChanged), "{other}");
        assert_eq!(updates.go_back(other), Err(Refusal::VersionChanged), "{other}");
    }
    assert!(!folder.join(REQUEST_FILE).exists());
    assert!(updates.update("0.2.0", false).is_ok_and(|view| view.changing()));
    let text = std::fs::read(folder.join(REQUEST_FILE)).map_err(|error| error.to_string())?;
    let request = Request::read(&text).ok_or("the request can't be read")?;
    assert_eq!(request.release.as_deref(), Some("0.2.0-5-aaaaaaaaaaaa"));
    assert_eq!(updates.update("0.2.0", false), Err(Refusal::Busy));
    Ok(())
}

pub fn updates_at_night_are_on_until_someone_turns_them_off<T: Updates>(folder: &Path) -> Result<(), Refusal> {
    let open = || T::open(Some(folder.to_owned()));
    assert!(open().view().automatic);
    assert!(!open().choose(false)?.automatic);
    assert!(folder.join(AUTOMATIC_FILE).exists());
    assert!(!open().view().automatic);
    assert!(open().choose(true)?.automatic);
    Ok(())
}

#[macro_export]
macro_rules! updates_contract {
    ($updates:ty, $folder:expr) => {
        #[test]
        fn without_a_manager_nothing_can_be_asked() {
            $crate::contract::without_a_manager_nothing_can_be_asked::<$updates>();
        }

        #[test]
        fn only_the_offered_version_can_be_asked_for() {
            let folder = $folder;
            $crate::contract::only_the_offered_version_can_be_asked_for::<$updates>(folder.path()).unwrap();
        }

        #[test]
        fn updates_at_night_are_on_until_someone_turns_them_off() {
            let folder = $folder;
            $crate::contract::updates_at_night_are_on_until_someone_turns_them_off::<$updates>(folder.path()).unwrap();
        }
    };
}
