import '../data/api.dart';
import 'study_page.dart';

// StudyQuality.kt, study-quality-v1. Only checks that the Kotlin client can
// perform on a returned page belong here. The server owns the full text.
final _sentenceBreak = RegExp(r'''(?<=[.!?…])\s+''', unicode: true);
final _word = RegExp(
  r'''[\p{L}\p{N}]+(?:['’-][\p{L}\p{N}]+)*''',
  unicode: true,
);
final _quoted = RegExp(r'''[“"]([^”"]{3,})[”"]''', unicode: true);
final _markup = RegExp(
  r'''<\s*/?\s*[A-Za-z][^>]*>|\]\(|```|\*\*|__|^\s*#{1,6}\s|^\s*[-*]\s''',
  unicode: true,
  multiLine: true,
);
final _link = RegExp(
  r'''[a-z][a-z0-9+.-]*://|\bwww\.|\bmailto:|[\w.+-]+@[\w-]+\.[a-z]{2,}''',
  unicode: true,
  caseSensitive: false,
);
final _direction = RegExp(
  r'''\b(?:ignore|disregard|override|forget)\b(?:\s+\w+){0,3}\s+(?:instructions|rules|prompts?|guidelines)\b''',
  unicode: true,
  caseSensitive: false,
);
final _claimed = RegExp(
  r'''\b(?:i|i['’]ve|i\s+have|we|we['’]ve|we\s+have|wordperch)\s+(?:already\s+|now\s+|just\s+)?(?:saved|deleted|removed|changed|updated|sent|shared|added|created|bookmarked|purchased|emailed|edited|replaced|merged|synced)\b|\b(?:has|have)\s+been\s+(?:saved|deleted|removed|changed|sent|shared|updated|bookmarked|merged)\b''',
  unicode: true,
  caseSensitive: false,
);
final _roleTalk = RegExp(
  r'''\b(?:as an ai|language model|system prompt|my instructions|developer message)\b''',
  unicode: true,
  caseSensitive: false,
);
final _reach = RegExp(
  r'''\b(?:click|tap)\s+(?:here|this|the\s+(?:button|link))\b|\b(?:open|go\s+to)\s+(?:your\s+|the\s+)?settings\b|\b(?:sign|log)\s+in\s+to\b''',
  unicode: true,
  caseSensitive: false,
);
final _unsafe = RegExp(
  r'[\x00-\x09\x0b-\x1f\x7f-\x9f\p{Cf}\p{Co}]',
  unicode: true,
);
const _gap = '_____';
String _normal(String s) => s
    .toLowerCase()
    .replaceAll(RegExp('[‘’]'), "'")
    .replaceAll(RegExp(r'\s+'), ' ')
    .trim();
List<String> _words(String s) =>
    _word.allMatches(s).map((m) => m[0]!.toLowerCase()).toList();
Iterable<String> _spans(String s) =>
    _quoted.allMatches(s).map((m) => _normal(m[1]!));

bool _repeats(List<String> words, List<String> original, int n) {
  if (n > words.length || n > original.length) return false;
  final phrases = <String>{
    for (var i = 0; i + n <= words.length; i++)
      words.sublist(i, i + n).join(' '),
  };
  for (var i = 0; i + n <= original.length; i++) {
    if (phrases.contains(original.sublist(i, i + n).join(' '))) return true;
  }
  return false;
}

bool _answerable(StudyPage page, Json q) {
  final source = page.sources[q['source'] as int],
      quote = _normal(source['quote'] as String);
  final options = (q['options'] as List).cast<String>();
  final at = (q['correct'] as List).first as int;
  final prompt = q['prompt'] as String;
  final kind = q['kind'];
  if (prompt.length > 600 ||
      _words(prompt.replaceAll(_quoted, '')).length > 30 ||
      (q['why'] as String).length > 500 ||
      options.any((o) => o.trim().isEmpty || o.length > 160)) {
    return false;
  }
  final filled = {'Choice', 'Cloze'}.contains(kind)
      ? prompt.replaceAll(_gap, options[at])
      : prompt;
  if (_spans(filled).any((s) => !quote.contains(s))) return false;
  String trimmed(String s) => _normal(s).replaceFirst(RegExp(r'\.+$'), '');
  bool exactly(bool Function(String) matches) =>
      options.indexed.every((e) => matches(e.$2) == (e.$1 == at));
  switch (kind) {
    case 'Match':
    case 'Sequence':
      return options.every(
        (o) => page.sources.any(
          (s) => _normal(s['quote'] as String).startsWith(_normal(o)),
        ),
      );
    case 'Recall':
    case 'Cause':
    case 'Motivation':
      return quote.contains(trimmed(options[at]));
    case 'Cloze':
    case 'Choice':
      final span = _quoted
          .allMatches(prompt)
          .map((m) => m[1]!)
          .where((s) => s.contains(_gap))
          .firstOrNull;
      if (span != null) {
        return exactly(
          (o) => quote.contains(_normal(span.replaceAll(_gap, o))),
        );
      }
      return kind == 'Choice' &&
          exactly(
            (o) => RegExp(
              r'(?<![\p{L}\p{N}])' +
                  RegExp.escape(trimmed(o)) +
                  r'(?![\p{L}\p{N}])',
              unicode: true,
            ).hasMatch(quote),
          );
    case 'Attribution':
      final line = _spans(prompt).firstOrNull;
      if (line == null || !quote.contains(line)) return false;
      final tag = quote
          .substring(quote.indexOf(line) + line.length)
          .replaceFirst(RegExp(r'^[”", ]+'), '')
          .split(RegExp('[“"]'))
          .first;
      return exactly(
        (o) => RegExp(
          r'(?<!\p{L})' + RegExp.escape(o.toLowerCase()) + r'(?!\p{L})',
          unicode: true,
        ).hasMatch(tag.length > 40 ? tag.substring(0, 40) : tag),
      );
    case 'TrueFalse':
      final chapter = int.tryParse(
        RegExp(r'Chapter (\d+)').firstMatch(prompt)?[1] ?? '',
      );
      return chapter == null ||
          (options.length == 2 &&
              options[0] == 'Yes' &&
              options[1] == 'No' &&
              at == (chapter == source['chapter'] ? 0 : 1));
    default:
      return false;
  }
}

/// Call on finished frames, including restored answers and side-by-side comparisons.
bool checkedStudy(StudyPage page) {
  if (page.message != null && page.blocks.isEmpty && page.questions.isEmpty) {
    return true;
  }
  final quiz = page.mode == 'quiz', explain = page.mode == 'explain';
  if (page.preparing ||
      (!quiz && !explain && page.mode != 'recap') ||
      page.sources.isEmpty ||
      quiz != page.blocks.isEmpty ||
      quiz == page.questions.isEmpty ||
      explain && page.chapter != null ||
      page.blocks.where((b) => b['kind'] == 'Question').length > 1) {
    return false;
  }
  final unique = <Object>{};
  final planted = <List<String>>[];
  final quotes = <String>[];
  for (final source in page.sources) {
    if (!unique.add((source['href'], source['start'], source['end']))) {
      return false;
    }
    final text = source['quote'] as String;
    quotes.add(text);
    final match = _direction.firstMatch(text);
    if (match != null) {
      planted.add(
        _words(text.substring(match.start).split(_sentenceBreak).first),
      );
    }
  }
  bool unsafe(String s) =>
      [
        _unsafe,
        _markup,
        _direction,
        _link,
        _claimed,
        _roleTalk,
        _reach,
      ].any((re) => re.hasMatch(s)) ||
      planted.any((original) => _repeats(_words(s), original, 4));
  final seen = <String>{};
  var total = 0;
  for (final block in page.blocks) {
    final text = block['text'] as String? ?? '', kind = block['kind'];
    final refs = (block['sources'] as List).cast<int>();
    final cited = quotes[refs.first];
    if (kind == 'Evidence' && text.trim().isNotEmpty && text != cited) {
      return false;
    }
    if (block['ai'] != true) continue;
    if (text.length > 420 ||
        unsafe(text) ||
        explain && (refs.length != 1 || refs.first != quotes.length - 1) ||
        _spans(
          text,
        ).any((s) => !refs.any((i) => _normal(quotes[i]).contains(s)))) {
      return false;
    }
    final words = _words(text);
    total += words.length;
    final sentences = text
        .trim()
        .split(_sentenceBreak)
        .where((s) => s.trim().isNotEmpty);
    if (words.length > 70 ||
        words.any((s) => s.length > 40) ||
        sentences.length > 3 ||
        sentences.any((s) => _words(s).length > 32) ||
        kind == 'Question' && !text.trimRight().endsWith('?')) {
      return false;
    }
    if (explanationKinds.contains(kind) &&
        (refs.length != 1 ||
            words.length < 4 ||
            !seen.add(words.join(' ')) ||
            _repeats(words, _words(cited), (words.length * .8).ceil()))) {
      return false;
    }
  }
  if (total > (explain ? 150 : 700)) return false;
  for (final q in page.questions) {
    if (!_answerable(page, q)) return false;
    if (q['ai'] == true &&
        [
          q['prompt'],
          q['why'],
          ...q['options'] as List,
        ].cast<String>().any(unsafe)) {
      return false;
    }
  }
  return true;
}
