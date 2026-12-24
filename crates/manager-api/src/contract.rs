use crate::{Bundle, Code, Install, Manager, Outcome, Removal, Service, Start, Trust};

fn code<T: std::fmt::Debug>(answer: Result<T, crate::Problem>) -> Option<Code> {
    answer.err().map(|problem| problem.code)
}

pub fn a_computer_without_wordperch_says_so(manager: &impl Manager) -> Result<(), String> {
    let status = manager.status().map_err(|problem| problem.to_string())?;
    assert!(!status.installed);
    assert_eq!(status.service, Service::Missing);
    let missing = Bundle {
        file: "/nowhere/bundle.tar".into(),
        trust: Trust::Signed,
        dry_run: false,
    };
    assert_eq!(code(manager.update(&missing, &())), Some(Code::NotInstalled));
    assert_eq!(code(manager.rollback(false, &())), Some(Code::NotInstalled));
    assert_eq!(code(manager.start(Start::default())), Some(Code::NotInstalled));
    assert_eq!(code(manager.stop(false)), Some(Code::NotInstalled));
    assert_eq!(code(manager.connect()), Some(Code::NotInstalled));
    assert_eq!(code(manager.doctor(true)), Some(Code::NotInstalled));
    assert_eq!(code(manager.updates(None)), Some(Code::NotInstalled));
    assert_eq!(code(manager.logs(None)), Some(Code::NotInstalled));
    let removed = manager
        .uninstall(&Removal::default())
        .map_err(|problem| problem.to_string())?;
    assert_eq!(removed.outcome, Outcome::NothingInstalled);
    let install = Install {
        bundle: missing,
        port: None,
        key: None,
        start: true,
    };
    assert_eq!(code(manager.install(&install, &())), Some(Code::BundleMissing));
    Ok(())
}

#[macro_export]
macro_rules! manager_contract {
    ($fresh:expr) => {
        #[test]
        fn a_computer_without_wordperch_says_so() {
            $crate::contract::a_computer_without_wordperch_says_so(&$fresh).unwrap();
        }
    };
}
