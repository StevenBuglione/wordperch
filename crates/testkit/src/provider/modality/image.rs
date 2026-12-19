use wordperch_core::utf16;

use super::super::declaration::IMAGE_DESCRIPTION;
use super::super::{BoxFuture, Failure, Modality};
use super::{
    A, ImageDescriptionProvider, ImageRequest, Kind, Kit, ModalityProvider, ReaderChoice, Subject, Supported,
    Unsupported, refused,
};
use crate::expected::Expected;

pub trait ImageSubject: Subject {
    fn provider(&self) -> &dyn ImageDescriptionProvider;
    fn image(&self) -> Vec<u8>;
    fn media_type(&self) -> &str;
    fn context(&self) -> Vec<String>;
}

#[derive(Debug)]
pub struct ImageDescriptions;

fn image_request(
    subject: &dyn ImageSubject,
    image: Vec<u8>,
    media_type: &str,
    max_cost: Option<i64>,
) -> Result<ImageRequest, Failure> {
    let choice = ReaderChoice::new(Modality::Image, "figure").map_err(refused)?;
    ImageRequest::new(A, image, media_type, subject.context(), choice, max_cost).map_err(refused)
}

impl Kind for ImageDescriptions {
    type Subject = dyn ImageSubject;
    const TASK: &'static str = IMAGE_DESCRIPTION;

    fn provider(subject: &Self::Subject) -> &dyn ModalityProvider {
        subject.provider()
    }

    fn supported<'a>(
        subject: &'a Self::Subject,
        _: &'a str,
        max_cost: Option<i64>,
    ) -> BoxFuture<'a, Result<Supported, Failure>> {
        let request = image_request(subject, subject.image(), subject.media_type(), max_cost);
        Box::pin(async move {
            let result = subject.provider().describe(request?).await?;
            Ok(Supported {
                said: vec![result.description],
                receipt: result.receipt,
            })
        })
    }

    fn unsupported<'a>(subject: &'a Self::Subject, _: &'a str) -> Vec<Unsupported<'a>> {
        let provider = subject.provider();
        let describe = |request: Result<ImageRequest, Failure>| -> BoxFuture<'a, Result<(), Failure>> {
            Box::pin(async move { provider.describe(request?).await.map(drop) })
        };
        let oversized = vec![0; provider.max_image_bytes() + 1];
        vec![
            (
                "an image type it doesn't take",
                describe(image_request(subject, subject.image(), "image/x-unknown", None)),
            ),
            (
                "an image over its size limit",
                describe(image_request(subject, oversized, subject.media_type(), None)),
            ),
        ]
    }

    fn private_text(subject: &Self::Subject) -> Vec<String> {
        subject.context()
    }
}

pub async fn a_chosen_figure_is_described_from_its_approved_context(
    kit: &mut Kit<ImageDescriptions>,
) -> anyhow::Result<()> {
    let subject = kit.open().await;
    subject.connect(A);
    let provider = subject.provider();
    let image = subject.image();
    assert!(
        provider.media_types().iter().any(|t| t == subject.media_type()) && image.len() <= provider.max_image_bytes(),
        "the subject's figure is one it takes"
    );
    let result = provider
        .describe(image_request(&*subject, image, subject.media_type(), None).expected("valid")?)
        .await;
    let result = result.expected("described")?;
    kit.watch.saw_text(&result.description);
    assert!(!utf16::is_blank(&result.description));
    assert!(!result.citations.is_empty(), "it cites the approved context");
    let context = subject.context();
    for citation in &result.citations {
        let real = usize::try_from(citation.passage).is_ok_and(|i| i < context.len());
        assert!(real && !utf16::is_blank(&citation.label), "a real context entry");
    }
    Ok(())
}

pub async fn only_the_readers_own_choice_of_image_sends_it(kit: &mut Kit<ImageDescriptions>) -> anyhow::Result<()> {
    let subject = kit.open().await;
    let voice = ReaderChoice::new(Modality::Voice, "figure").expected("valid")?;
    let request = ImageRequest::new(A, subject.image(), subject.media_type(), subject.context(), voice, None);
    assert!(request.is_err());
    Ok(())
}
