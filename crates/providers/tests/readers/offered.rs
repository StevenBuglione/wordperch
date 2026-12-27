use std::sync::atomic::AtomicBool;

use super::*;

const NOT_OFFERED: &str = "ai_provider_not_found";

fn switched(readers: ReaderProviders) -> (Arc<AtomicBool>, ReaderProviders) {
    let on = Arc::new(AtomicBool::new(true));
    let kept = Arc::clone(&on);
    (on, readers.while_offered(Arc::new(move || kept.load(Ordering::SeqCst))))
}

async fn sending(receipt: &Recorded) {
    for _ in 0..200 {
        if receipt.log().len() >= 2 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert!(receipt.log().len() >= 2, "nothing was sent");
}

#[tokio::test]
async fn turning_an_account_off_ends_the_answer_that_is_running_and_the_one_that_waits() {
    let (_, readers) = scripted(Act::Hang, Some(usage(3)));
    let (on, readers) = switched(readers);
    let readers = Arc::new(readers);
    let start = || {
        let (readers, receipt) = (Arc::clone(&readers), Arc::new(Recorded::new()));
        let kept = Arc::clone(&receipt);
        let run = tokio::spawn(async move { code(readers.run("ann", request("explain"), &*kept).await) });
        (run, receipt)
    };
    let (running, receipt) = start();
    sending(&receipt).await;
    let (waiting, unsent) = start();
    tokio::time::sleep(Duration::from_millis(20)).await;
    on.store(false, Ordering::SeqCst);
    let ended = tokio::time::timeout(Duration::from_secs(5), running).await;
    assert_eq!(ended.unwrap().unwrap(), NOT_OFFERED);
    assert_eq!(receipt.log(), ["sending", "reference gen-1", "reconciled"]);
    assert_eq!(waiting.await.unwrap(), NOT_OFFERED);
    assert_eq!(unsent.log(), Vec::<String>::new());
}

#[tokio::test]
async fn an_account_that_is_off_sends_nothing_and_answers_again_once_it_is_back_on() {
    let (_, readers) = scripted(Act::Answer(explanation("keel bell rang twice")), None);
    let (on, readers) = switched(readers);
    on.store(false, Ordering::SeqCst);
    let receipt = Recorded::new();
    assert_eq!(
        code(readers.run("ann", request("explain"), &receipt).await),
        NOT_OFFERED
    );
    assert_eq!(receipt.log(), Vec::<String>::new());
    on.store(true, Ordering::SeqCst);
    readers.run("ann", request("explain"), &receipt).await.unwrap();
    assert_eq!(receipt.log(), ["sending", "finished"]);
}

#[tokio::test]
async fn taking_ai_away_from_one_reader_ends_their_answer_and_no_one_elses() {
    let (_, readers) = scripted(Act::Hang, None);
    let without = Arc::new(Mutex::new(String::new()));
    let kept = Arc::clone(&without);
    let readers = Arc::new(readers.while_permitted(Arc::new(move |reader| *kept.lock().unwrap() != reader)));
    let start = |reader: &'static str| {
        let (readers, receipt) = (Arc::clone(&readers), Arc::new(Recorded::new()));
        let kept = Arc::clone(&receipt);
        let mut asked = request("explain");
        asked.reader = reader.into();
        let run = tokio::spawn(async move { code(readers.run(reader, asked, &*kept).await) });
        (run, receipt)
    };
    let ((ann, first), (bob, second)) = (start("ann"), start("bob"));
    sending(&first).await;
    sending(&second).await;
    "ann".clone_into(&mut without.lock().unwrap());
    let ended = tokio::time::timeout(Duration::from_secs(5), ann).await;
    assert_eq!(ended.unwrap().unwrap(), "permission_denied");
    assert!(!bob.is_finished());
    bob.abort();
    let (again, unsent) = start("ann");
    assert_eq!(again.await.unwrap(), "permission_denied");
    assert_eq!(unsent.log(), Vec::<String>::new());
}

#[tokio::test]
async fn an_answer_that_fails_because_its_program_was_taken_away_says_so() {
    let (_, readers) = scripted(Act::Fail(Problem::Unavailable), None);
    let looks = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let first_only = move || looks.fetch_add(1, Ordering::SeqCst) == 0;
    let readers = readers.while_offered(Arc::new(first_only));
    let receipt = Recorded::new();
    assert_eq!(
        code(readers.run("ann", request("explain"), &receipt).await),
        NOT_OFFERED
    );
}

#[tokio::test]
async fn signing_out_elsewhere_ends_the_answer_and_names_the_reason() {
    let (_, readers) = scripted(Act::Hang, None);
    let readers = Arc::new(readers);
    let receipt = Arc::new(Recorded::new());
    let (running, kept) = (Arc::clone(&readers), Arc::clone(&receipt));
    let run = tokio::spawn(async move { code(running.run("ann", request("explain"), &*kept).await) });
    sending(&receipt).await;
    readers.disconnect("ann").await.unwrap();
    let ended = tokio::time::timeout(Duration::from_secs(5), run).await.unwrap();
    let ended = ended.unwrap();
    assert!(ended.ends_with("_signed_out"), "{ended}");
}
