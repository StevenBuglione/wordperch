//! Between html5ever's tokenizer and its tree builder: the two places where jsoup's tree differs from the HTML
//! standard's in text the EPUB code reads.
//!
//! - **Line breaks.** The standard turns every CR and CRLF into LF before tokenizing; jsoup keeps them. Each LF in
//!   a text token that stands for a line break in the source is given back the break as written. The tokenizer
//!   counts lines as it consumes them, so the breaks a token holds are the ones consumed since the last token
//!   whose breaks were all accounted for. An LF from a reference (`&#10;`) consumes no break and stays. The first
//!   line break after `<pre>`, `<listing>` or `<textarea>` stays LF, so html5ever drops it as jsoup drops CR, LF
//!   or CRLF there. In attribute values an LF is given back the source break only when every break inside the tag
//!   was written the same way; a tag that mixes them keeps LF (a documented difference).
//! - **Whitespace after `</body>` and `</html>`.** The standard reads it with the "in body" rules, into the body;
//!   jsoup appends it to the `html` element (after `</body>`) or the document (after `</html>`). The whitespace
//!   html5ever appends in those modes is moved there once the mode is known: the next token that is not
//!   whitespace or a comment raises html5ever's "unexpected token in insertion mode `AfterBody`" error, which says
//!   the run really was after the body.
//! - **`<noscript>`.** jsoup reads its contents as markup ([`super::island`]); the tree builder only learns where
//!   the island ends.

use std::cell::{Cell, RefCell};

use html5ever::tendril::StrTendril;
use html5ever::tokenizer::states::RawKind;
use html5ever::tokenizer::{Tag, TagKind, Token, TokenSink, TokenSinkResult};
use html5ever::tree_builder::TreeBuilder;
use html5ever::{LocalName, local_name};

use super::island::{Island, Outcome};
use super::sink::{After, Sink};
use super::{DOCUMENT, NodeId};

/// How one line break was written.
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

/// The line breaks of `input` in order, counted as html5ever counts lines.
fn breaks(input: &str) -> Vec<Break> {
    let bytes = input.as_bytes();
    let mut found = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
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

/// Which after-body mode the tree builder is in, as far as the tokens show, and since which appended text run.
#[derive(Debug, Clone, Copy)]
struct AfterRun {
    after: After,
    since: usize,
}

/// The tree builder, wrapped.
pub(super) struct Jsoup {
    pub(super) builder: TreeBuilder<NodeId, Sink>,
    breaks: Vec<Break>,
    /// How many of `breaks` belong to tokens already processed.
    used: Cell<usize>,
    /// The last token was a `pre`, `listing` or `textarea` start tag.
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

    /// Breaks consumed by the tokenizer by the time a token on `line` is emitted.
    fn consumed(&self, line: u64) -> usize {
        usize::try_from(line.saturating_sub(1))
            .unwrap_or(usize::MAX)
            .min(self.breaks.len())
    }

    fn text(&self, text: &StrTendril, line: u64) -> StrTendril {
        let consumed = self.consumed(line);
        // Only the tree builder drops the first break, and an island never reaches it.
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
            let form = self.breaks[self.used.get()];
            self.used.set(self.used.get() + 1);
            // html5ever drops a leading LF after `<pre>`; jsoup drops the break, however it was written.
            out.push_str(if after_pre && i == 0 { "\n" } else { form.text() });
        }
        StrTendril::from(out)
    }

    fn tag(&self, tag: &mut Tag, line: u64) {
        let consumed = self.consumed(line);
        let inside = &self.breaks[self.used.get().min(consumed)..consumed];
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

    /// Gives back line breaks, then hands the token on.
    fn rewrite(&self, token: Token, line: u64) -> Token {
        let token = match token {
            Token::CharacterTokens(text) => Token::CharacterTokens(self.text(&text, line)),
            Token::TagToken(mut tag) => {
                self.tag(&mut tag, line);
                Token::TagToken(tag)
            }
            Token::ParseError(_) => token,
            other => {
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

    /// Whether `token` leaves an after-body mode as it is: whitespace, comments, doctypes, `<html>`, errors.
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
            _ => None,
        }
    }

    /// After a token: moves the whitespace an after-body run put in the body, and follows the mode.
    fn follow(&self, keeps_mode: bool, end_tag: Option<LocalName>, errors_before: usize) {
        let sink = &self.builder.sink;
        let errors: Vec<_> = sink.unexpected.borrow()[errors_before..].to_vec();
        let run = *self.run.borrow();
        if let Some(run) = run
            && !keeps_mode
        {
            // The token left the mode, or was never in it: only html5ever's error says which.
            if let Some(&(_, at)) = errors.iter().find(|(after, _)| *after == Some(run.after)) {
                self.move_run(run, at);
            }
            *self.run.borrow_mut() = None;
        }
        // An end tag the tree builder ignored (in a table, say) left the mode as it was.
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
        let runs: Vec<_> = sink.appended.borrow()[run.since..until.max(run.since)].to_vec();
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
            // The tree builder made the element and waits for its raw text; jsoup reads markup instead.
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
