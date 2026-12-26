use super::claims::{Span, claims, support};
use super::search::{
    about_the_book, clean, echoes_instructions, ends_in_fragment, grounded, loosely_grounded, sentence_with,
    short_label, whole_sentences,
};
use super::{AskAnswer, AskMoment, Blocks, Draft, Pending, Prose, STOPPED, UNANSWERED, moment, moment_at, same};
use crate::rules::pattern::{Case, P, Regex, contains_ignoring_case};
use crate::rules::scope::order;
use crate::rules::text::{remove_suffix, string, trim, u};

impl Pending {
    #[must_use]
    pub fn trusting(self) -> Self {
        Self { trusting: true, ..self }
    }

    #[must_use]
    pub fn pointing(self) -> Self {
        Self { pointing: true, ..self }
    }

    pub fn without_model(self) -> AskAnswer {
        let base = self.base.clone();
        self.explain(base)
    }

    pub fn finish(
        self,
        draft: Result<Option<Draft>, String>,
        strict: bool,
        blocks: Blocks,
    ) -> Result<AskAnswer, String> {
        let draft = match draft {
            Err(reason) if reason == STOPPED => return Err(reason),
            Err(reason) if strict => {
                return Err(if reason == "openrouter_failed" {
                    UNANSWERED.to_owned()
                } else {
                    reason
                });
            }
            Err(_) | Ok(None) if !strict => return Ok(self.without_model()),
            Err(_) | Ok(None) => return Err(UNANSWERED.to_owned()),
            Ok(Some(draft)) => draft,
        };
        let written = self.written(&draft, strict, blocks)?;
        Ok(self.explain(written))
    }

    fn written(&self, draft: &Draft, strict: bool, blocks: Blocks) -> Result<AskAnswer, String> {
        let parts: Vec<&[u16]> = self.excerpts.iter().map(Vec::as_slice).collect();
        let source = crate::rules::text::join(&parts, "\n");
        let base = &self.base;
        let title = match self.subjects.first() {
            Some(s) => s.clone(),
            None => clean(&u(&draft.title), 60)
                .filter(|t| self.trusting || contains_ignoring_case(&source, t))
                .map_or_else(|| base.title.clone(), |t| string(&t)),
        };
        let mut facts: Vec<Vec<u16>> = Vec::new();
        for f in draft
            .facts
            .iter()
            .filter_map(|f| clean(&u(f), if self.trusting { 300 } else { 90 }))
        {
            let keep = !echoes_instructions(&f)
                && !self.repeats_the_question(&f)
                && self.supports(&f, &source)
                && self.whole(&f, &source);
            if keep && !facts.contains(&f) {
                facts.push(f);
            }
        }
        facts.truncate(4);
        let because = clean(
            &whole_sentences(&u(&draft.because)),
            if self.trusting { 1200 } else { 320 },
        )
        .filter(|b| self.supports(b, &source) && !echoes_instructions(b) && !self.repeats_the_question(b));
        let (title16, base16) = (u(&title), u(&base.title));
        let subtitle = clean(&u(&draft.subtitle), 70).filter(|s| {
            (self.trusting || grounded(s, &source))
                && !echoes_instructions(s)
                && self.whole(s, &source)
                && !same(s, &title16)
                && !same(s, &base16)
        });
        let moments = self.draft_moments(draft);
        if self.pointing && moments.is_empty() {
            return Err(UNANSWERED.to_owned());
        }
        let follow_ups: Vec<String> = draft
            .follow_ups
            .iter()
            .filter_map(|f| clean(&u(f), 60))
            .filter(|f| f.last() == Some(&u16::from(b'?')))
            .take(3)
            .map(|f| string(&f))
            .collect();
        if facts.is_empty() && because.is_none() {
            return if strict {
                Err(UNANSWERED.to_owned())
            } else {
                Ok(base.clone())
            };
        }
        let components = blocks(draft.open_ui.as_deref());
        Ok(AskAnswer {
            title,
            subtitle: subtitle.map(|s| string(&s)),
            facts: facts.iter().map(|f| string(f)).collect(),
            because: because.map(|b| string(&b)),
            open_ui: draft.open_ui.clone().filter(|_| !components.is_empty()),
            components,
            moments: if moments.is_empty() {
                base.moments.clone()
            } else {
                moments
            },
            follow_ups: if follow_ups.is_empty() {
                base.follow_ups.clone()
            } else {
                follow_ups
            },
            written: true,
            ..base.clone()
        })
    }

    fn repeats_the_question(&self, line: &[u16]) -> bool {
        let bare = |text: &[u16]| trim(remove_suffix(trim(text), "?")).to_vec();
        let asked = bare(&u(&self.question));
        !asked.is_empty() && same(&bare(line), &asked)
    }

    fn supports(&self, line: &[u16], source: &[u16]) -> bool {
        self.trusting || grounded(line, source) && !about_the_book(line)
    }

    fn whole(&self, line: &[u16], source: &[u16]) -> bool {
        self.trusting || !ends_in_fragment(line, source)
    }

    fn names_the_subject(&self, text: &[u16]) -> bool {
        self.focus.iter().any(|name| contains_ignoring_case(text, name))
    }

    fn draft_moments(&self, draft: &Draft) -> Vec<AskMoment> {
        let mut out: Vec<((i32, bool), AskMoment)> = Vec::new();
        for m in &draft.moments {
            let Some((p, excerpt)) = usize::try_from(m.excerpt)
                .ok()
                .and_then(|i| Some((self.passages.get(i)?, self.excerpts.get(i)?)))
            else {
                continue;
            };
            let Some(label) = clean(&u(&m.label), 200).map(|l| short_label(&l, 48)) else {
                continue;
            };
            if self.pointing && !self.names_the_subject(&p.text) {
                continue;
            }
            let label = if loosely_grounded(&label, excerpt) {
                label
            } else if self.pointing {
                u(self.subjects.first().unwrap_or(&self.base.title))
            } else {
                continue;
            };
            let at = order(p.chapter);
            if out.iter().any(|(known, _)| *known == at) {
                continue;
            }
            out.push((at, moment(p, &label, &sentence_with(&p.text, &self.focus))));
        }

        out.sort_by_key(|(at, _)| *at);
        out.truncate(5);
        out.into_iter().map(|(_, moment)| moment).collect()
    }

    fn explain(&self, result: AskAnswer) -> AskAnswer {
        let Some(moments) = &self.explained else { return result };
        let evidence = if moments.len() > 1 && result.components.iter().any(|c| c == "Compare") {
            "Compare"
        } else if moments.len() > 1 {
            "Trail"
        } else {
            "Sources"
        };
        let lang = format!("root = Stack([Summary(), {evidence}()])");
        let mut chapters: Vec<i32> = Vec::new();
        for m in moments {
            if self.numbered && m.chapter > 0 && !chapters.contains(&m.chapter) {
                chapters.push(m.chapter);
            }
        }
        AskAnswer {
            title: "Your passage".to_owned(),
            open_ui: Some(lang),
            components: vec!["Summary".to_owned(), evidence.to_owned()],
            moments: moments.clone(),
            chapters,
            ..result
        }
    }

    pub fn prose(self, reply: Result<Prose, String>) -> Result<AskAnswer, String> {
        let reply = reply?;
        let (spaced, list) = markers();
        let raw = u(&reply.text);
        let joined = list.replace(&raw, |m| {
            let inside = string(m.group(&raw, 1));
            let mut out = String::new();
            for n in inside.split(',') {
                out.push('[');
                out.push_str(wordperch_core::utf16::trim(n));
                out.push(']');
            }
            u(&out)
        });
        let claimed = claims(&joined, spaced);
        let mut said = claimed.iter();
        let mut order: Vec<(usize, Span)> = Vec::new();
        let renumbered = spaced.replace(&joined, |m| {
            let i: usize = string(m.group(&joined, 2)).parse().unwrap_or(0);
            let claim = said.next().map_or(&[][..], Vec::as_slice);
            let Some(p) = i.checked_sub(1).and_then(|i| self.passages.get(i)) else {
                return Vec::new();
            };
            let source = (i, support(&p.text, claim, &self.focus));
            let n = order.iter().position(|&o| o == source).unwrap_or_else(|| {
                order.push(source);
                order.len() - 1
            }) + 1;
            [m.group(&joined, 1).to_vec(), u(&format!("[{n}]"))].concat()
        });
        let text = trim(&renumbered).to_vec();
        let bare = spaced.replace(&text, |_| Vec::new());
        let empty = trim(remove_suffix(trim(&bare), "?")).is_empty();
        if empty || self.repeats_the_question(&bare) {
            return Err(UNANSWERED.to_owned());
        }
        let moments: Vec<AskMoment> = order
            .iter()
            .filter_map(|&(i, span)| Some(moment_at(self.passages.get(i.checked_sub(1)?)?, span, self.numbered)))
            .collect();
        let mut chapters: Vec<i32> = Vec::new();
        for m in &moments {
            if self.numbered && m.chapter > 0 && !chapters.contains(&m.chapter) {
                chapters.push(m.chapter);
            }
        }
        let title = self
            .subjects
            .first()
            .cloned()
            .unwrap_or_else(|| string(remove_suffix(&u(&self.question), "?")));
        Ok(AskAnswer {
            moments,
            chapters,
            written: true,
            prose: Some(string(&text)),
            reasoning: Some(reply.reasoning).filter(|r| !wordperch_core::utf16::is_blank(r)),
            ..AskAnswer::new(&self.question, self.base.up_to, title)
        })
    }
}

pub(super) fn markers() -> &'static (Regex, Regex) {
    static MARKERS: std::sync::OnceLock<(Regex, Regex)> = std::sync::OnceLock::new();
    MARKERS.get_or_init(|| {
        use crate::rules::pattern::{digit, lit, plus, spaces};
        let number = || P::Rep(Box::new(P::One(digit)), 1, 3);
        let spaced = P::Seq(vec![
            P::Cap(1, Box::new(spaces(0))),
            lit("["),
            P::Cap(2, Box::new(number())),
            lit("]"),
        ]);
        let list = P::Seq(vec![
            lit("["),
            P::Cap(
                1,
                Box::new(P::Seq(vec![
                    number(),
                    plus(P::Seq(vec![spaces(0), lit(","), spaces(0), number()])),
                ])),
            ),
            lit("]"),
        ]);
        (Regex::new(spaced, 2, Case::Exact), Regex::new(list, 1, Case::Exact))
    })
}
