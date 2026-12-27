use wordperch_notebook_api::{KnownPage, Packet, StorySoFar};

pub(crate) fn known(packet: &Packet) -> impl Iterator<Item = &str> {
    let read = packet.reading.read.iter().map(|passage| passage.text.as_str());
    let scraps = packet
        .scraps
        .iter()
        .flat_map(|scrap| [scrap.quote.as_str(), scrap.text.as_str()]);
    let pages = packet.pages.iter().flat_map(shown);
    let told = match &packet.story {
        StorySoFar::Ours { page, .. } | StorySoFar::Theirs { page } => Some(page),
        StorySoFar::Untold | StorySoFar::OutOfReach => None,
    };
    let asked = packet.questions.iter().map(|question| question.block.text.as_str());
    let title = [packet.title.as_str()];
    let whole = title.into_iter().chain(read).chain(scraps).chain(pages);
    whole.chain(told.into_iter().flat_map(shown)).chain(asked)
}

pub(super) fn told_by_book_or_reader(packet: &Packet) -> impl Iterator<Item = &str> {
    let read = packet.reading.read.iter().map(|passage| passage.text.as_str());
    let scraps = packet
        .scraps
        .iter()
        .flat_map(|scrap| [scrap.quote.as_str(), scrap.text.as_str()]);
    let blocks = packet.pages.iter().flat_map(|page| &page.blocks);
    let own = blocks.filter(|block| block.by_reader).map(|block| block.text.as_str());
    [packet.title.as_str()].into_iter().chain(read).chain(scraps).chain(own)
}

pub(super) fn chapters(packet: &Packet) -> u64 {
    let last = packet.reading.read.iter().filter_map(|passage| passage.chapter).max();
    last.and_then(|last| u64::try_from(last).ok()).unwrap_or(0)
}

fn shown(page: &KnownPage) -> impl Iterator<Item = &str> {
    let title = [page.title.as_str()];
    title
        .into_iter()
        .chain(page.blocks.iter().map(|block| block.text.as_str()))
}
