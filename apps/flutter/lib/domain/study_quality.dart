import 'study_page.dart';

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

bool checkedStudy(StudyPage page) {
  if (page.message != null && page.blocks.isEmpty) {
    return true;
  }
  final explain = page.mode == 'explain';
  if (page.preparing ||
      (!explain && page.mode != 'recap') ||
      page.sources.isEmpty ||
      page.blocks.isEmpty ||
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
  return true;
}
