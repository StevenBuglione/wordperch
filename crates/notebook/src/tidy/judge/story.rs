use wordperch_core::utf16;
use wordperch_notebook_api::StorySoFar;

use super::super::answer::{About, Story};
use super::super::draft::{Target, Words, linked};
use super::super::said;
use super::{FACT, IDEA, Judge, Judged, UNREADABLE, new_id, same};

impl Judge<'_> {
    pub(super) fn story(&mut self, story: &Story, about: About) -> Judged<bool> {
        if utf16::is_blank(&story.text) {
            return Ok(false);
        }
        if !said::story(&story.text) {
            self.drop(IDEA);
            return Ok(false);
        }
        if !self.facts.numbers_are_known(&story.text) {
            self.drop(FACT);
            return Ok(false);
        }
        let people = self
            .everyone
            .iter()
            .filter(|target| self.persons.contains(&target.page));
        let mut words = Words::new("paragraph", said::paragraphs(&story.text));
        words.spans = linked(&words.text, &people.collect::<Vec<_>>()).0;
        match &self.packet.story {
            StorySoFar::OutOfReach => return Err(UNREADABLE),
            StorySoFar::Untold => {
                let target = Target::new(new_id()?, story_title(&story.title, about));
                self.steps.make(&target, "story", &self.packet.book);
                self.steps.add(&target.page, &new_id()?, words, None);
            }
            StorySoFar::Ours { page, block } => {
                words.fields.clone_from(&block.fields);
                words.sources.clone_from(&block.sources);
                self.steps.open(&page.id, page.revision);
                self.steps.change(&page.id, &block.id, words);
            }
            StorySoFar::Theirs { page } => {
                self.steps.open(&page.id, page.revision);
                self.steps.add(&page.id, &new_id()?, words, None);
            }
        }
        Ok(true)
    }
}

fn story_title(title: &str, about: About) -> String {
    let ours = match about {
        About::Fiction => "The story so far",
        About::Nonfiction => "The argument so far",
    };
    let english = ["The story so far", "The argument so far"]
        .iter()
        .any(|known| same(known, title));
    if english || !said::title(title) {
        ours.to_owned()
    } else {
        said::line(title)
    }
}
