use std::collections::VecDeque;
use std::time::{Duration, Instant};

use wordperch_core::utf16;
use wordperch_harness_api::{Input, Output};
use wordperch_intelligence_api::voice::purpose::Purpose;
use wordperch_voice_api::Talking;

use super::saver::whole_words;
use super::{Live, Talk, Wire, send_all};
use crate::voice::board::Leaving;
use crate::voice::purpose;

const CONTINUE: &str = "continue";
const BYTES_IN_A_MILLISECOND: usize = 48;
const KEPT: usize = 4;
const TAIL: usize = 20;
pub(super) const READING: &str = "reading";
const FINISHED: &str = "finished";

pub(super) struct Opens {
    pub(super) purpose: Purpose,
    pub(super) first: bool,
    lines: Vec<String>,
    unspoken: bool,
    echo: Option<u32>,
    proposed: Option<u32>,
    said: VecDeque<(u32, String)>,
    quiet: Duration,
    silent: Option<Instant>,
    spoke: bool,
    offered: bool,
}

fn question(text: &str) -> bool {
    let text = text.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, '"' | '”' | '’' | ')'));
    text.ends_with(['?', '？', '؟'])
}

impl Opens {
    pub(super) fn new(talk: &Talk) -> Option<Self> {
        let purpose = talk.purpose.as_ref()?.purpose;
        let first = talk.agent.abilities().opens;
        Some(Self::with(purpose, first, &talk.language, talk.limits.quiet))
    }

    fn with(purpose: Purpose, first: bool, language: &str, quiet: i64) -> Self {
        Self {
            purpose,
            first,
            lines: first.then(|| purpose::opening(purpose, language)).into_iter().collect(),
            unspoken: first,
            echo: None,
            proposed: None,
            said: VecDeque::new(),
            quiet: Duration::from_secs(quiet.unsigned_abs()),
            silent: None,
            spoke: false,
            offered: false,
        }
    }

    fn echoed(&mut self, output: &Output) -> bool {
        match output {
            Output::Heard { turn, text, .. } => {
                let text = utf16::trim(text);
                let ours = |line: &String| line == text || line.contains(text) && self.doubtful(*turn);
                let echoed = !text.is_empty() && self.lines.iter().any(ours);
                if echoed {
                    self.echo = Some(*turn);
                }
                echoed
            }
            Output::Audio { .. } | Output::Answer { .. } => {
                self.unspoken = false;
                false
            }
            _ => false,
        }
    }

    fn doubtful(&self, turn: u32) -> bool {
        self.unspoken || self.echo == Some(turn)
    }

    pub(super) fn answered(&mut self, answer: u32, text: &str, last: bool, now: Instant) {
        match self.said.back_mut() {
            Some((known, said)) if *known == answer => {
                if !last || said.is_empty() {
                    said.push_str(text);
                }
            }
            _ => self.said.push_back((answer, text.to_owned())),
        }
        while self.said.len() > KEPT {
            self.said.pop_front();
        }
        if last {
            self.silent = Some(self.silent.map_or(now, |silent| silent.max(now)));
        }
    }

    pub(super) fn sounded(&mut self, bytes: usize, now: Instant) {
        let lasts = Duration::from_millis(u64::try_from(bytes / BYTES_IN_A_MILLISECOND).unwrap_or(0));
        self.silent = Some(self.silent.map_or(now, |silent| silent.max(now)) + lasts);
    }

    pub(super) fn heard(&mut self, text: &str, last: bool, now: Instant) {
        let spoke = last && !utf16::trim(text).is_empty();
        self.spoke |= spoke;
        self.silent = (!spoke).then_some(now);
    }

    pub(super) const fn wrote(&mut self) {
        self.spoke = true;
        self.silent = None;
    }

    pub(super) fn touched(&mut self, now: Instant) {
        self.silent = self.silent.map(|_| now);
    }

    fn due(&self) -> Option<Instant> {
        let thinking = if self.first {
            self.purpose == Purpose::Remember && !self.spoke && !self.offered
        } else {
            !self.asked()
        };
        let patience = if thinking { self.quiet * 2 } else { self.quiet };
        self.silent.map(|silent| silent + patience)
    }

    fn asked(&self) -> bool {
        self.said.back().is_some_and(|(_, said)| question(said))
    }

    fn wakes(&self, now: Instant) -> Option<Duration> {
        self.due().map(|due| due.saturating_duration_since(now))
    }

    fn offers(&mut self) -> Option<&'static str> {
        let unanswered = self.purpose == Purpose::Remember && !self.spoke;
        if !self.first || self.offered || self.asked() && !unanswered {
            return None;
        }
        self.offered = true;
        self.unspoken = true;
        self.silent = None;
        self.lines.push(purpose::SILENT.to_owned());
        Some(purpose::SILENT)
    }

    fn heard_to(&self, answer: u32, at: usize) -> Option<String> {
        let (_, said) = self.said.iter().find(|(known, _)| *known == answer)?;
        if at >= utf16::utf16_len(said) {
            return None;
        }
        let heard: Vec<&str> = whole_words(said, at).split_whitespace().collect();
        let tail = heard.get(heard.len().saturating_sub(TAIL)..).unwrap_or_default();
        Some(purpose::heard_to(&tail.join(" ")))
    }
}

impl Live<'_> {
    pub(super) async fn begin(&mut self, talking: &mut dyn Talking) {
        let Some(line) = self.opens.as_ref().and_then(|opens| opens.lines.first()) else {
            return;
        };
        self.answers.ask();
        self.timings.opens(Instant::now());
        talking.say(Input::Text(line.clone())).await;
    }

    pub(super) fn echoed(&mut self, output: &Output) -> bool {
        self.opens.as_mut().is_some_and(|opens| opens.echoed(output))
    }

    pub(super) fn noted(&mut self) {
        if let Some(opens) = &mut self.opens {
            opens.touched(Instant::now());
        }
    }

    pub(super) fn holds(&mut self, action: &str, turn: u32) -> bool {
        let offered = self.actions.gate.offered().iter().any(|offered| offered == action);
        let Some(opens) = self.opens.as_mut().filter(|_| offered && action == CONTINUE) else {
            return false;
        };
        opens.proposed = Some(turn);
        true
    }

    pub(super) async fn heard_to(&self, talking: &mut dyn Talking, answer: u32, at: usize) {
        let told = self.opens.as_ref().filter(|_| self.answers.cut(answer));
        if let Some(told) = told.and_then(|opens| opens.heard_to(answer, at)) {
            talking.say(Input::Noticed(told)).await;
        }
    }

    pub(super) fn quiet_for(&self, now: Instant) -> Option<Duration> {
        let listens = self.microphone.hears() && !self.board.unsure() && !self.board.working();
        self.opens.as_ref().filter(|_| listens)?.wakes(now)
    }

    pub(super) async fn leaves<C: crate::Config>(
        &mut self,
        talking: &mut dyn Talking,
        socket: &impl Wire,
    ) -> Option<&'static str> {
        let proposed = self.opens.as_mut().filter(|_| !self.board.unsure());
        if let Some(turn) = proposed.and_then(|opens| opens.proposed.take())
            && !self.board.agrees()
        {
            return send_all(socket, self.actions.proposed::<C>(CONTINUE, turn)).await;
        }
        match self.board.leaving() {
            Some(Leaving::Reading) => return Some(READING),
            Some(Leaving::Quietly) => return Some(FINISHED),
            None => {}
        }
        if self.quiet_for(Instant::now()) != Some(Duration::ZERO) {
            return None;
        }
        let Some(offer) = self.opens.as_mut().and_then(Opens::offers) else {
            return Some(FINISHED);
        };
        self.answers.ask();
        talking.say(Input::Text(offer.to_owned())).await;
        None
    }
}

#[cfg(test)]
#[path = "opens/tests.rs"]
mod tests;
