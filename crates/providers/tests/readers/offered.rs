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
