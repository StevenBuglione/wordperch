"""Bounded public references for character portraits."""

import json
import re
from urllib import parse, request


WIKIPEDIA = "https://en.wikipedia.org"
DUNE_WIKI = "https://dune.fandom.com"
VISUAL_TERMS = re.compile(r"\b(?:eyes?|hair|face|skin|tall|short|build|appearance|portrait|wears|\w+-eyed|\w+-haired)\b", re.I)
DESCRIPTION_SECTION = re.compile(r"(?ims)^={2,5}\s*(?:description|physical (?:description|appearance|characteristics)|character description)\s*={2,5}\s*\n(.*?)(?=^={2,5}[^=]|\Z)")


def public_label(value, maximum):
    if not isinstance(value, str):
        return ""
    label = " ".join(value.split())
    if not 0 < len(label) <= maximum or not label[0].isalnum():
        return ""
    if all(char.isalnum() or char in " .,'’&:!?()-" for char in label):
        return label
    return ""


def wiki_json(endpoint, **params):
    url = endpoint + "?" + parse.urlencode(dict(params, format="json", formatversion="2"))
    try:
        headers = {"User-Agent": "Wordperch/0.2 (fictional character reference lookup)", "Accept": "application/json"}
        with request.urlopen(request.Request(url, headers=headers), timeout=6) as response:
            raw = response.read(384_001)
        if len(raw) <= 384_000:
            result = json.loads(raw)
            if isinstance(result, dict):
                return result
    except (OSError, ValueError):
        pass
    return {}


def appearance_lines(text):
    # Dedicated description sections typically separate the visual details from plot summaries.
    sections = DESCRIPTION_SECTION.findall(text)
    if sections:
        text = "\n".join(sections)
    text = re.sub(r"<ref\b[^>]*/>|<ref\b[^>]*>.*?</ref>", "", text, flags=re.I | re.S)
    text = re.sub(r"\[\[(?:[^\]\n]*\|)?([^\]\n]+)\]\]", r"\1", text)
    lines = (line.strip(" '|") for line in re.split(r"(?<=[.!?])\s+|\n+", text) if not line.lstrip().startswith("{{"))
    matches = [line[:420] for line in lines if VISUAL_TERMS.search(line) and 6 < len(line) <= 420]
    return "\n".join(matches[:16])[:3900]


def references(subject, work):
    subject = public_label(subject, 90)
    work = public_label(work, 120)
    if not subject or not work:
        return []
    sources = []
    if re.match(r"^Dune(?:$|[ :,(])", work, re.I):
        parsed = wiki_json(DUNE_WIKI + "/api.php", action="parse", page=subject, prop="wikitext", redirects=1).get("parse", {})
        if (type(parsed.get("pageid")) is int and isinstance(parsed.get("wikitext"), str)
                and isinstance(parsed.get("title"), str)):
            text = appearance_lines(parsed["wikitext"])
            if text:
                sources.append({"title": f'{parsed["title"]} · Dune Wiki',
                                "url": f'{DUNE_WIKI}/wiki/{parse.quote(parsed["title"].replace(" ", "_"), safe="")}',
                                "text": text})
    if sources:
        return sources
    result = wiki_json(WIKIPEDIA + "/w/api.php", action="query", generator="search", gsrsearch=f'"{subject}" fictional character',
                      gsrlimit=3, prop="extracts", exintro=1, explaintext=1, exchars=1200)
    pages = sorted(result.get("query", {}).get("pages", []), key=lambda page: page.get("index", 99))
    for page in pages:
        if type(page.get("pageid")) is not int or not isinstance(page.get("title"), str):
            continue
        extract = page.get("extract", "")
        if not extract:
            continue
        raw = wiki_json(WIKIPEDIA + "/w/api.php", action="parse", pageid=page["pageid"], prop="wikitext").get("parse", {})
        body = raw.get("wikitext", "")
        snippets = appearance_lines(body) if isinstance(body, str) else ""
        sources.append({"title": f'{page["title"]} · Wikipedia', "url": f'{WIKIPEDIA}/?curid={page["pageid"]}',
                        "text": extract[:1200] + "\n" + snippets})
        if len(sources) == 2:
            break
    return sources
