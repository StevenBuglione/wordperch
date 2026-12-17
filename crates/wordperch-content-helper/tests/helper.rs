//! The real helper program, started by `wordperch_content::helper::Helper` as the server starts it.

use wordperch_content::helper::{Helper, HelperError, Job, JobResult, Limits, PROTOCOL, Reply};

fn helper(limits: Limits) -> Helper {
    Helper::new(env!("CARGO_BIN_EXE_wordperch-content-helper"), limits)
}

#[test]
fn answers_one_job_and_exits() {
    let reply = helper(Limits::default()).run(Job::Echo {
        text: "the tide turned twice ✓".into(),
    });
    assert_eq!(
        reply.expect("a reply"),
        Reply::Done {
            result: JobResult::Echo {
                text: "the tide turned twice ✓".into()
            }
        }
    );
}

#[test]
fn refuses_another_protocol() {
    let request = format!(r#"{{"protocol":{},"job":{{"kind":"echo","text":"x"}}}}"#, PROTOCOL + 1);
    match helper(Limits::default()).exchange(request.as_bytes()) {
        Err(HelperError::Crashed { stderr, .. }) => assert!(stderr.contains("protocol"), "{stderr}"),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn refuses_what_is_not_a_request() {
    match helper(Limits::default()).exchange(b"{\"protocol\":1,\"job\":{\"kind\":\"format-the-disk\"}}") {
        Err(HelperError::Crashed { stderr, .. }) => assert!(stderr.contains("not a request"), "{stderr}"),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn runs_under_the_limits_it_is_given() {
    let limits = Limits {
        memory_bytes: 512 << 20,
        cpu_seconds: 7,
        file_bytes: 3 << 20,
        ..Limits::default()
    };
    let reply = helper(limits).run(Job::Limits).expect("a reply");
    let expected = JobResult::Limits {
        memory_bytes: Some(512 << 20),
        cpu_seconds: Some(7),
        file_bytes: Some(3 << 20),
        core_bytes: Some(0),
    };
    assert_eq!(reply, Reply::Done { result: expected });
}

#[test]
fn refuses_a_limit_it_does_not_know() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_wordperch-content-helper"))
        .arg("--unlimited=1")
        .output()
        .expect("the helper runs");
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown argument"));
}
