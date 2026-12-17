//! jsoup's "noscript islands": what a `<noscript>` holds, read as markup of its own (`HtmlTreeBuilder`'s
//! `processNoscriptToken`), where the HTML standard, with scripting on, reads it as raw text up to the first
//! `</noscript>`.
//!
//! Inside an island every start tag becomes an HTML element under the current one; void elements and self-closed
//! known ones close at once; `title` and `textarea` read their text as RCDATA and jsoup's data elements (`script`,
//! `style` and the rest) as raw text; an end tag closes the nearest open element of its name inside the island,
//! or is ignored; `</noscript>` (or the end of the input) closes the whole island. The tokenizer stays in its data
//! state, so a `</noscript>` inside a comment, an attribute or a raw-text element does not end the island.

use html5ever::interface::{ElementFlags, NodeOrText, TreeSink};
use html5ever::tokenizer::states::RawKind;
use html5ever::tokenizer::{TagKind, Token, TokenSinkResult};
use html5ever::{LocalName, QualName, ns};

use super::NodeId;
use super::sink::Sink;

const VOID: &[&str] = &[
    "meta", "link", "base", "frame", "img", "br", "wbr", "embed", "hr", "input", "keygen", "col", "area", "basefont",
    "bgsound", "param", "source", "track",
];
const RCDATA: &[&str] = &["title", "textarea"];
const DATA: &[&str] = &["iframe", "noembed", "noframes", "script", "style", "xmp"];
/// jsoup's default HTML tag set beyond the void, RCDATA and data tags: a self-closed one of these closes.
const KNOWN: &[&str] = &[
    "html",
    "head",
    "body",
    "frameset",
    "noscript",
    "section",
    "nav",
    "aside",
    "hgroup",
    "header",
    "footer",
    "p",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "dialog",
    "search",
    "ul",
    "ol",
    "pre",
    "div",
    "blockquote",
    "address",
    "figure",
    "figcaption",
    "form",
    "fieldset",
    "dl",
    "dt",
    "dd",
    "li",
    "table",
    "caption",
    "thead",
    "tfoot",
    "tbody",
    "colgroup",
    "tr",
    "th",
    "td",
    "details",
    "menu",
    "plaintext",
    "template",
    "article",
    "main",
    "center",
    "dir",
    "applet",
    "marquee",
    "listing",
    "object",
    "font",
    "tt",
    "i",
    "b",
    "u",
    "big",
    "small",
    "em",
    "strong",
    "dfn",
    "code",
    "samp",
    "kbd",
    "var",
    "cite",
    "abbr",
    "time",
    "acronym",
    "mark",
    "ruby",
    "rt",
    "rp",
    "rtc",
    "a",
    "map",
    "q",
    "sub",
    "sup",
    "bdo",
    "span",
    "select",
    "label",
    "audio",
    "video",
    "canvas",
    "optgroup",
    "option",
    "legend",
    "datalist",
    "output",
    "progress",
    "meter",
    "summary",
    "data",
    "bdi",
    "s",
    "strike",
    "nobr",
    "ins",
    "del",
    "button",
    "picture",
    "slot",
    "rb",
];

/// An open island: its `noscript` element and the elements open inside it.
#[derive(Debug)]
pub(super) struct Island {
    boundary: NodeId,
    open: Vec<(NodeId, LocalName)>,
}

/// What a token did to an island.
pub(super) enum Outcome {
    Continue(TokenSinkResult<NodeId>),
    /// The island is over; the token goes to the tree builder.
    Closed(Token),
}

impl Island {
    pub(super) fn new(boundary: NodeId) -> Self {
        Self {
            boundary,
            open: Vec::new(),
        }
    }

    fn current(&self) -> NodeId {
        self.open.last().map_or(self.boundary, |(id, _)| *id)
    }

    pub(super) fn process(&mut self, sink: &Sink, token: Token) -> Outcome {
        let current = self.current();
        match token {
            Token::CharacterTokens(text) => sink.append(&current, NodeOrText::AppendText(text)),
            Token::NullCharacterToken => sink.append(&current, NodeOrText::AppendText("\0".into())),
            Token::CommentToken(text) => {
                let comment = sink.create_comment(text);
                sink.append(&current, NodeOrText::AppendNode(comment));
            }
            Token::TagToken(tag) if tag.kind == TagKind::StartTag => {
                let name = tag.name.clone();
                let qual = QualName::new(None, ns!(html), name.clone());
                let element = sink.create_element(qual, tag.attrs, ElementFlags::default());
                sink.append(&current, NodeOrText::AppendNode(element));
                if VOID.contains(&&*name) {
                    return Outcome::Continue(TokenSinkResult::Continue);
                }
                let known = KNOWN.contains(&&*name) || RCDATA.contains(&&*name) || DATA.contains(&&*name);
                if tag.self_closing && known {
                    return Outcome::Continue(TokenSinkResult::Continue);
                }
                self.open.push((element, name.clone()));
                if tag.self_closing {
                    return Outcome::Continue(TokenSinkResult::Continue);
                }
                if RCDATA.contains(&&*name) {
                    return Outcome::Continue(TokenSinkResult::RawData(RawKind::Rcdata));
                }
                if DATA.contains(&&*name) {
                    return Outcome::Continue(TokenSinkResult::RawData(RawKind::Rawtext));
                }
            }
            Token::TagToken(tag) if &*tag.name == "noscript" => return Outcome::Closed(Token::TagToken(tag)),
            Token::TagToken(tag) => {
                if let Some(at) = self.open.iter().rposition(|(_, name)| *name == tag.name) {
                    self.open.truncate(at);
                }
            }
            Token::EOFToken => return Outcome::Closed(Token::EOFToken),
            Token::DoctypeToken(_) | Token::ParseError(_) => {}
        }
        Outcome::Continue(TokenSinkResult::Continue)
    }
}
