use std::fmt::Debug;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};

use wordperch_core::db::Db;

use crate::gate::{Outcome, Receipt, Usage};
use crate::readers::ReaderProviders;
use crate::task::{Draft, TaskRequest, TaskResult};
use crate::{
    AccountProvider, AccountStatus, BoxFuture, Capability, Declaration, Disconnection, Failure, Hosts, Problem, SignIn,
    Surface,
};

const READER: &str = "ann";
const OTHER: &str = "bob";
const CODE: &str = "synthetic-code";
const PASSAGE: &str = "The keel bell rang twice before the tide turned.";

#[derive(Debug)]
pub struct Bench {
    declaration: Declaration,
    answer: Result<TaskResult, Failure>,
}

impl Bench {
    fn answering(answer: Result<Draft, Problem>) -> Arc<dyn AccountProvider> {
        Arc::new(Self {
            declaration: Declaration {
                id: "synthetic".into(),
                label: "Synthetic".into(),
                recipient: "Synthetic".into(),
                payer: crate::READER_PAYS.into(),
                tasks: vec![Capability {
                    task: "explain",
                    prose: false,
                }],
                cost: "Nothing.".into(),
                data_handling: "Nothing leaves the test.".into(),
                monogram: None,
                via: None,
            },
            answer: answer
                .map(|draft| TaskResult {
                    draft,
                    usage: Usage::default(),
                })
                .map_err(Failure::new),
        })
    }

    fn explaining(evidence: &str) -> Arc<dyn AccountProvider> {
        Self::answering(Ok(Draft::Explanation {
            meaning: "A warning.".into(),
            evidence: evidence.into(),
        }))
    }
}

struct Flow;

impl SignIn for Flow {
    fn authorize_url(&self) -> &'static str {
        "https://synthetic.test/authorize"
    }
    fn domain(&self) -> &'static str {
        "synthetic.test"
    }
    fn prepare(&self, pasted: &str) -> Result<String, Failure> {
        if pasted == CODE {
            Ok(pasted.to_owned())
        } else {
            Err(Failure::new(Problem::SignInCodeFormat))
        }
    }
    fn submit(&self, _code: String) -> BoxFuture<'_, Result<AccountStatus, Failure>> {
        Box::pin(async { Ok(AccountStatus::Connected) })
    }
    fn cancel(&self) {}
}

impl AccountProvider for Bench {
    fn declaration(&self) -> &Declaration {
        &self.declaration
    }
    fn status<'a>(&'a self, _reader: &'a str) -> BoxFuture<'a, Result<AccountStatus, Failure>> {
        Box::pin(async { Ok(AccountStatus::Connected) })
    }
    fn begin_sign_in<'a>(&'a self, _reader: &'a str) -> BoxFuture<'a, Result<Box<dyn SignIn>, Failure>> {
        Box::pin(async {
            let flow: Box<dyn SignIn> = Box::new(Flow);
            Ok(flow)
        })
    }
    fn disconnect<'a>(&'a self, _reader: &'a str) -> BoxFuture<'a, Result<Disconnection, Failure>> {
        Box::pin(async { Ok(Disconnection::Removed) })
    }
    fn run(&self, _request: TaskRequest) -> BoxFuture<'_, Result<TaskResult, Failure>> {
        let answer = self.answer.clone();
        Box::pin(async { answer })
    }
}

#[derive(Debug, Default)]
struct Kept(Mutex<Vec<&'static str>>);

impl Kept {
    fn note(&self, step: &'static str) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).push(step);
    }
    fn steps(&self) -> Vec<&'static str> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl<D: Db> Receipt<D> for Kept {
    fn sending(&self) -> Pin<Box<dyn Future<Output = Result<(), D::Failure>> + Send + '_>> {
        self.note("sending");
        Box::pin(async { Ok(()) })
    }
    fn ceiling(&self) -> Option<i64> {
        None
    }
    fn reference(&self, _id: &str) {
        self.note("reference");
    }
    fn settle(&self, outcome: Outcome) {
        self.note(match outcome {
            Outcome::Finished(_) => "finished",
            Outcome::Rejected(_) => "rejected",
            Outcome::Reconciled(_) => "reconciled",
            Outcome::Refused => "refused",
            Outcome::Unsent => "unsent",
            Outcome::Unknown => "unknown",
        });
    }
}

fn held<T, E: Debug>(step: &str, result: Result<T, E>) -> Result<T, String> {
    result.map_err(|error| format!("{step}: {error:?}"))
}

pub type Connect<D, P> = fn(Arc<dyn AccountProvider>) -> <P as Hosts<D>>::ReaderProviders;

pub async fn a_television_never_signs_in<D, P>(connect: Connect<D, P>) -> Result<(), String>
where
    D: Db,
    P: Hosts<D>,
    D::Failure: Debug,
{
    let readers = connect(Bench::explaining("keel bell"));
    assert!(readers.begin(READER, Surface::Tv).await.is_err());
    let handoff = held("handoff", readers.handoff(READER, Surface::Tv))?;
    assert!(readers.redeem(READER, Surface::Tv, &handoff.reference).await.is_err());
    let phone = readers.redeem(READER, Surface::Phone, &handoff.reference).await;
    let pending = held("redeem on a phone", phone)?;
    assert!(readers.complete(READER, Surface::Tv, &pending.id, CODE).await.is_err());
    Ok(())
}

pub async fn a_sign_in_belongs_to_the_reader_who_began_it<D, P>(connect: Connect<D, P>) -> Result<(), String>
where
    D: Db,
    P: Hosts<D>,
    D::Failure: Debug,
{
    let readers = connect(Bench::explaining("keel bell"));
    let pending = held("begin", readers.begin(READER, Surface::Web).await)?;
    assert_eq!(pending.domain, "synthetic.test");
    assert_eq!(readers.progress(READER, &pending.id), "waiting");
    assert_eq!(readers.progress(OTHER, &pending.id), "cancelled");
    readers.cancel_sign_in(OTHER, &pending.id);
    let complete = |reader, code| readers.complete(reader, Surface::Web, &pending.id, code);
    assert!(complete(OTHER, CODE).await.is_err());
    assert!(complete(READER, "not the code").await.is_err());
    assert_eq!(
        held("complete", complete(READER, CODE).await)?,
        AccountStatus::Connected
    );
    assert!(complete(READER, CODE).await.is_err(), "a sign-in completes once");
    Ok(())
}

pub async fn a_handoff_is_redeemed_once_by_its_own_reader<D, P>(connect: Connect<D, P>) -> Result<(), String>
where
    D: Db,
    P: Hosts<D>,
    D::Failure: Debug,
{
    let readers = connect(Bench::explaining("keel bell"));
    let handoff = held("handoff", readers.handoff(READER, Surface::Tv))?;
    held(
        "redeem",
        readers.redeem(READER, Surface::Phone, &handoff.reference).await,
    )?;
    assert!(
        readers
            .redeem(READER, Surface::Phone, &handoff.reference)
            .await
            .is_err()
    );
    assert_eq!(readers.handed(READER, &handoff.reference), "waiting");
    assert_eq!(readers.handed(OTHER, &handoff.reference), "expired");
    let handoff = held("second handoff", readers.handoff(READER, Surface::Tv))?;
    assert!(readers.redeem(OTHER, Surface::Phone, &handoff.reference).await.is_err());
    assert_eq!(readers.handed(READER, &handoff.reference), "cancelled");
    Ok(())
}

pub async fn a_receipt_is_settled_as_the_task_ended<D, P>(connect: Connect<D, P>) -> Result<(), String>
where
    D: Db,
    P: Hosts<D>,
    D::Failure: Debug,
{
    let request = || TaskRequest::new(READER, "explain", vec![PASSAGE.to_owned()]);
    for (provider, answered, ending) in [
        (Bench::explaining("keel bell rang twice"), true, "finished"),
        (Bench::explaining("not in the passage"), false, "rejected"),
        (Bench::answering(Err(Problem::Quota)), false, "refused"),
    ] {
        let kept = Kept::default();
        let result = connect(provider).run(READER, request(), &kept).await;
        assert_eq!(result.is_ok(), answered, "{ending}: {result:?}");
        assert_eq!(kept.steps(), ["sending", ending]);
    }
    Ok(())
}

pub async fn a_provider_that_signed_the_reader_out_shows_signed_out<D, P>(connect: Connect<D, P>) -> Result<(), String>
where
    D: Db,
    P: Hosts<D>,
    D::Failure: Debug,
{
    let readers = connect(Bench::answering(Err(Problem::SignedOut)));
    assert_eq!(held("status", readers.status(READER).await)?, AccountStatus::Connected);
    let request = TaskRequest::new(READER, "explain", vec![PASSAGE.to_owned()]);
    assert!(readers.run(READER, request, &Kept::default()).await.is_err());
    assert_eq!(
        held("status after", readers.status(READER).await)?,
        AccountStatus::SignedOut
    );
    assert_eq!(
        held("another reader", readers.status(OTHER).await)?,
        AccountStatus::Connected
    );
    assert!(held("disconnect", readers.disconnect(READER).await)?.removed);
    Ok(())
}

#[macro_export]
macro_rules! providers_contract {
    ($db:ty, $providers:ty, $connect:expr) => {
        $crate::providers_contract!(@tests $db, $providers, $connect;
            a_television_never_signs_in,
            a_sign_in_belongs_to_the_reader_who_began_it,
            a_handoff_is_redeemed_once_by_its_own_reader,
            a_receipt_is_settled_as_the_task_ended,
            a_provider_that_signed_the_reader_out_shows_signed_out,
        );
    };
    (@tests $db:ty, $providers:ty, $connect:expr; $($name:ident,)*) => {
        $(
            #[tokio::test]
            async fn $name() -> Result<(), String> {
                $crate::contract::$name::<$db, $providers>($connect).await
            }
        )*
    };
}
