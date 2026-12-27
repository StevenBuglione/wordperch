use std::fmt::Write as _;
use std::sync::LazyLock;

use axum::body::Body;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use regex::Regex;
use wordperch_core::language::Language;

#[derive(Debug, Clone)]
pub struct Release {
    pub version: String,
    pub build: u32,
    pub changelog: Option<String>,
    pub local_build: bool,
}

impl Release {
    pub fn json(&self) -> String {
        let mut answer = serde_json::json!({ "version": self.version, "build": self.build });
        if let Some(fields) = answer.as_object_mut().filter(|_| self.local_build) {
            fields.insert("localBuild".to_owned(), true.into());
        }
        answer.to_string()
    }

    pub(crate) fn notes_response(&self, language: Language) -> Response {
        let mut response = (StatusCode::OK, Body::from(self.notes(language))).into_response();
        let headers = response.headers_mut();
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
        headers.insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(
                "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
            ),
        );
        headers.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
        headers.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("text/html; charset=UTF-8"),
        );
        response
    }

    pub fn notes(&self, language: Language) -> String {
        let label = if self.version.starts_with("0.") {
            format!("{} Beta", self.version)
        } else {
            self.version.clone()
        };
        let running = if self.build > 0 {
            let local = if self.local_build {
                language.pick(", a local build", ", una compilación local")
            } else {
                ""
            };
            format!(
                "WordPerch {label}, {} {}{local}",
                language.pick("build", "compilación"),
                self.build
            )
        } else {
            format!(
                "WordPerch {label}, {}",
                language.pick("a development build", "una compilación de desarrollo")
            )
        };
        let body = self
            .changelog
            .as_deref()
            .map(render)
            .filter(|html| !html.trim().is_empty())
            .unwrap_or_else(|| {
                language
                    .pick(
                        "<p>No WordPerch release has been published yet. Changes appear here once the first one is.</p>",
                        "<p>Todavía no se ha publicado ninguna versión de WordPerch. Los cambios aparecerán aquí con la primera.</p>",
                    )
                    .to_owned()
            });
        format!(
            r#"<!DOCTYPE html>
<html lang="{code}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<style>
body{{font:16px/1.55 system-ui,-apple-system,"Segoe UI",sans-serif;max-width:44rem;margin:0 auto;padding:2rem 1.25rem 4rem;color:#1d1b18;background:#fbf8f3}}
h1{{font-size:1.6rem;margin:0 0 .25rem}}h2{{font-size:1.25rem;margin:2.2rem 0 .4rem;border-top:1px solid #e4ddd2;padding-top:1.4rem}}
h3{{font-size:1rem;margin:1.2rem 0 .3rem;color:#5d554a}}ul{{padding-left:1.2rem;margin:.3rem 0}}li{{margin:.2rem 0}}
p.running{{color:#5d554a;margin:0 0 1.5rem}}a{{color:#7a4b1d}}code{{font-size:.92em}}
@media (prefers-color-scheme:dark){{body{{color:#eee7dc;background:#191714}}h2{{border-color:#3a352e}}h3,p.running{{color:#b9ae9f}}a{{color:#e0a96d}}}}
</style></head><body>
<h1>{heading}</h1>
<p class="running">{runs} {}.</p>
{body}
</body></html>
"#,
            escape(&running),
            code = language.code(),
            title = language.pick("WordPerch release notes", "Notas de la versión de WordPerch"),
            heading = language.pick("Release notes", "Notas de la versión"),
            runs = language.pick("This server runs", "Este servidor usa"),
        )
    }
}

static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(#{1,4}) +(.*)$").unwrap_or_else(|_| unreachable!()));
static ITEM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^ {0,3}[*-] +(.*)$").unwrap_or_else(|_| unreachable!()));
static LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[([^\]]+)]\(([^)\t\n\x0B\x0C\r ]+)\)").unwrap_or_else(|_| unreachable!()));
static STRONG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\*\*([^*]+)\*\*").unwrap_or_else(|_| unreachable!()));
static CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"`([^`]+)`").unwrap_or_else(|_| unreachable!()));

pub(crate) fn render(markdown: &str) -> String {
    let mut out = String::new();
    let mut list = false;
    let close = |out: &mut String, list: &mut bool| {
        if *list {
            out.push_str("</ul>\n");
            *list = false;
        }
    };
    for raw in lines(markdown) {
        let line = raw.trim_end();
        if let Some(heading) = HEADING.captures(line) {
            close(&mut out, &mut list);
            let level = heading[1].len();
            if level == 1 {
                continue;
            }
            let tag = if level == 2 { "h2" } else { "h3" };
            let _ = writeln!(out, "<{tag}>{}</{tag}>", inline(&heading[2]));
        } else if let Some(item) = ITEM.captures(line) {
            if !list {
                out.push_str("<ul>\n");
                list = true;
            }
            let _ = writeln!(out, "<li>{}</li>", inline(&item[1]));
        } else if line.trim().is_empty() {
            close(&mut out, &mut list);
        } else {
            close(&mut out, &mut list);
            let _ = writeln!(out, "<p>{}</p>", inline(line.trim()));
        }
    }
    close(&mut out, &mut list);
    out
}

fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.split("\r\n").flat_map(|part| part.split(['\n', '\r']))
}

fn inline(text: &str) -> String {
    let html = escape(text);
    let html = LINK.replace_all(&html, |m: &regex::Captures<'_>| {
        if m[2].starts_with("https://") {
            format!("<a href=\"{}\">{}</a>", &m[2], &m[1])
        } else {
            m[1].to_owned()
        }
    });
    let html = STRONG.replace_all(&html, "<strong>$1</strong>");
    CODE.replace_all(&html, "<code>$1</code>").into_owned()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_release_please_markdown() {
        let markdown = "# Changelog\n\n## [0.2.0](https://example.test/compare) (2027-01-02)\n\n\n### Features\n\n* **reader:** keep the `place` <safely> ([#12](https://github.com/x/y/issues/12))\n* plain [link](http://insecure.test)\n\nA closing line.\r\n";
        assert_eq!(
            render(markdown),
            "<h2><a href=\"https://example.test/compare\">0.2.0</a> (2027-01-02)</h2>\n<h3>Features</h3>\n<ul>\n<li><strong>reader:</strong> keep the <code>place</code> &lt;safely&gt; (<a href=\"https://github.com/x/y/issues/12\">#12</a>)</li>\n<li>plain link</li>\n</ul>\n<p>A closing line.</p>\n"
        );
    }

    #[test]
    fn says_when_nothing_is_released() {
        let release = Release {
            version: "0.1.0".into(),
            build: 0,
            changelog: None,
            local_build: false,
        };
        let page = release.notes(Language::English);
        assert!(page.contains("This server runs WordPerch 0.1.0 Beta, a development build."));
        assert!(page.contains("No WordPerch release has been published yet."));
        assert_eq!(release.json(), r#"{"version":"0.1.0","build":0}"#);
        let local = Release {
            build: 7,
            local_build: true,
            ..release
        };
        assert_eq!(local.json(), r#"{"version":"0.1.0","build":7,"localBuild":true}"#);
        assert!(local.notes(Language::English).contains("build 7, a local build."));
        let spanish = local.notes(Language::Spanish);
        assert!(spanish.contains(r#"<html lang="es">"#));
        assert!(spanish.contains("Este servidor usa WordPerch 0.1.0 Beta, compilación 7, una compilación local."));
    }
}
