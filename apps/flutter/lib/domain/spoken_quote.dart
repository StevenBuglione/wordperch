typedef SpokenQuote = ({String before, String quote, String after});

final _word = RegExp(r'\S+');
const _pairs = {'“': '”', '«': '»', '„': '“'};

SpokenQuote spokenQuote(String said, {int words = 5}) {
  for (var at = 0; at < said.length; at++) {
    final close = _pairs[said[at]];
    if (close == null) continue;
    final ends = said.indexOf(close, at + 1);
    final inside = said.substring(at + 1, ends < 0 ? said.length : ends);
    if (_word.allMatches(inside).length < words) {
      if (ends < 0) break;
      at = ends;
      continue;
    }
    return (
      before: said.substring(0, at).trim(),
      quote: inside.trim(),
      after: ends < 0 ? '' : said.substring(ends + 1).trim(),
    );
  }
  return (before: said.trim(), quote: '', after: '');
}

String wordsUpTo(String said, int count) {
  if (count <= 0) return '';
  var seen = 0;
  for (final word in _word.allMatches(said)) {
    if (++seen == count) return said.substring(0, word.end);
  }
  return said;
}

int wordsIn(String said) => _word.allMatches(said).length;
