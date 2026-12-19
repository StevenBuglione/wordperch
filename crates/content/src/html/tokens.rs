use std::cell::{Cell, RefCell};

use html5ever::tendril::StrTendril;
use html5ever::tokenizer::states::RawKind;
use html5ever::tokenizer::{Tag, TagKind, Token, TokenSink, TokenSinkResult};
use html5ever::tree_builder::TreeBuilder;
use html5ever::{LocalName, local_name};

use super::island::{Island, Outcome};
use super::sink::{After, Sink};
use super::{DOCUMENT, NodeId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Break {
    Lf,
    Cr,
    CrLf,
}

impl Break {
    fn text(self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::Cr => "\r",
            Self::CrLf => "\r\n",
        }
    }
}

fn breaks(input: &str) -> Vec<Break> {
    let bytes = input.as_bytes();
    let mut found = Vec::new();
    let mut i = 0;
    while let Some(&byte) = bytes.get(i) {
        match byte {
            b'\r' if bytes.get(i + 1) == Some(&b'\n') => {
                found.push(Break::CrLf);
                i += 1;
            }
            b'\r' => found.push(Break::Cr),
            b'\n' => found.push(Break::Lf),
            _ => {}
        }
        i += 1;
    }
    found
}

#[derive(Debug, Clone, Copy)]
struct AfterRun {
    after: After,
    since: usize,
}

pub(super) struct Jsoup {
    pub(super) builder: TreeBuilder<NodeId, Sink>,
    breaks: Vec<Break>,
    used: Cell<usize>,
    after_pre: Cell<bool>,
    run: RefCell<Option<AfterRun>>,
    island: RefCell<Option<Island>>,
}

impl Jsoup {
    pub(super) fn new(builder: TreeBuilder<NodeId, Sink>, input: &str) -> Self {
        Self {
            builder,
            breaks: breaks(input),
            used: Cell::new(0),
            after_pre: Cell::new(false),
            run: RefCell::new(None),
            island: RefCell::new(None),
        }
    }

    fn consumed(&self, line: u64) -> usize {
        usize::try_from(line.saturating_sub(1))
            .unwrap_or(usize::MAX)
            .min(self.breaks.len())
    }

    fn text(&self, text: &StrTendril, line: u64) -> StrTendril {
        let consumed = self.consumed(line);
        let after_pre = self.after_pre.get() && self.island.borrow().is_none();
        if !text.contains('\n') || self.used.get() >= consumed {
            return text.clone();
        }
        let mut out = String::with_capacity(text.len() + 8);
        for (i, c) in text.char_indices() {
            if c != '\n' || self.used.get() >= consumed {
                out.push(c);
                continue;
            }
            let Some(&form) = self.breaks.get(self.used.get()) else {
                out.push(c);
                continue;
            };
            self.used.set(self.used.get() + 1);
            out.push_str(if after_pre && i == 0 { "\n" } else { form.text() });
        }
        StrTendril::from(out)
    }

    fn tag(&self, tag: &mut Tag, line: u64) {
        let consumed = self.consumed(line);
        let inside = self
            .breaks
            .get(self.used.get().min(consumed)..consumed)
            .unwrap_or_default();
        self.used.set(consumed);
        let Some(&form) = inside.first() else { return };
        if form == Break::Lf || inside.iter().any(|&b| b != form) {
            return;
        }
        for attribute in &mut tag.attrs {
            if attribute.value.contains('\n') {
                let value = attribute.value.replace('\n', form.text());
                attribute.value = StrTendril::from(value);
            }
        }
    }

    fn rewrite(&self, token: Token, line: u64) -> Token {
        let token = match token {
            Token::CharacterTokens(text) => Token::CharacterTokens(self.text(&text, line)),
            Token::TagToken(mut tag) => {
                self.tag(&mut tag, line);
                Token::TagToken(tag)
            }
            Token::ParseError(_) => token,
            other @ (Token::DoctypeToken(_) | Token::CommentToken(_) | Token::NullCharacterToken | Token::EOFToken) => {
                self.used.set(self.consumed(line).max(self.used.get()));
                other
            }
        };
        if !matches!(token, Token::ParseError(_)) {
            self.after_pre.set(
                matches!(&token, Token::TagToken(Tag { kind: TagKind::StartTag, name, self_closing: false, .. })
                if *name == local_name!("pre") || *name == local_name!("listing") || *name == local_name!("textarea")),
            );
        }
        token
    }

    fn keeps_mode(token: &Token) -> bool {
        match token {
            Token::CharacterTokens(text) => text.chars().all(|c| matches!(c, '\t' | '\n' | '\x0C' | '\r' | ' ')),
            Token::TagToken(tag) => tag.kind == TagKind::StartTag && tag.name == local_name!("html"),
            Token::CommentToken(_) | Token::DoctypeToken(_) | Token::ParseError(_) => true,
            Token::NullCharacterToken | Token::EOFToken => false,
        }
    }

    fn end_tag_name(token: &Token) -> Option<LocalName> {
        match token {
            Token::TagToken(tag) if tag.kind == TagKind::EndTag => Some(tag.name.clone()),
            Token::TagToken(_)
            | Token::DoctypeToken(_)
            | Token::CommentToken(_)
            | Token::CharacterTokens(_)
            | Token::NullCharacterToken
            | Token::EOFToken
            | Token::ParseError(_) => None,
        }
    }

    fn follow(&self, keeps_mode: bool, end_tag: Option<LocalName>, errors_before: usize) {
        let sink = &self.builder.sink;
        let errors: Vec<_> = sink
            .unexpected
            .borrow()
            .get(errors_before..)
            .unwrap_or_default()
            .to_vec();
        let run = *self.run.borrow();
        if let Some(run) = run
            && !keeps_mode
        {
            if let Some(&(_, at)) = errors.iter().find(|(after, _)| *after == Some(run.after)) {
                self.move_run(run, at);
            }
            *self.run.borrow_mut() = None;
        }
        let ignored = errors.iter().any(|(after, _)| after.is_none());
        let now = sink.appended.borrow().len();
        match end_tag {
            Some(name) if name == local_name!("body") && !ignored => {
                *self.run.borrow_mut() = Some(AfterRun {
                    after: After::Body,
                    since: now,
                });
            }
            Some(name) if name == local_name!("html") && !ignored => {
                if let Some(run) = run.filter(|r| r.after == After::Body) {
                    self.move_run(run, now);
                }
                *self.run.borrow_mut() = Some(AfterRun {
                    after: After::Html,
                    since: sink.appended.borrow().len(),
                });
            }
            _ => {}
        }
    }

    fn move_run(&self, run: AfterRun, until: usize) {
        let sink = &self.builder.sink;
        let runs: Vec<_> = sink
            .appended
            .borrow()
            .get(run.since..until.max(run.since))
            .unwrap_or_default()
            .to_vec();
        if runs.is_empty() {
            return;
        }
        let to = match run.after {
            After::Body => sink.html_element().unwrap_or(DOCUMENT),
            After::Html => DOCUMENT,
        };
        sink.move_text(&runs, to);
    }
}

impl TokenSink for Jsoup {
    type Handle = NodeId;

    fn process_token(&self, token: Token, line_number: u64) -> TokenSinkResult<NodeId> {
        let token = self.rewrite(token, line_number);
        let mut island = self.island.borrow_mut();
        if let Some(open) = island.as_mut() {
            match open.process(&self.builder.sink, token) {
                Outcome::Continue(result) => return result,
                Outcome::Closed(token) => {
                    *island = None;
                    drop(island);
                    return self.builder.process_token(token, line_number);
                }
            }
        }
        drop(island);
        let noscript = matches!(&token, Token::TagToken(Tag { kind: TagKind::StartTag, name, .. })
            if *name == local_name!("noscript"));
        let keeps_mode = Self::keeps_mode(&token);
        let end_tag = Self::end_tag_name(&token);
        let errors_before = self.builder.sink.unexpected.borrow().len();
        let result = self.builder.process_token(token, line_number);
        self.follow(keeps_mode, end_tag, errors_before);
        if noscript && matches!(result, TokenSinkResult::RawData(RawKind::Rawtext)) {
            *self.island.borrow_mut() = Some(Island::new(self.builder.sink.last_element.get()));
            return TokenSinkResult::Continue;
        }
        result
    }

    fn end(&self) {
        self.builder.end();
    }

    fn adjusted_current_node_present_but_not_in_html_namespace(&self) -> bool {
        self.builder.adjusted_current_node_present_but_not_in_html_namespace()
    }
}
