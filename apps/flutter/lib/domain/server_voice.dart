typedef Passage = ({
  String edition,
  String href,
  int start,
  int end,
  String speaker,
  String voice,
  int speed,
});

class ServerVoice {
  const ServerVoice(this.speaker, this.voice);
  static const _prefix = 'wordperch-speech:';
  final String speaker, voice;

  static ServerVoice? parse(String? stored) {
    if (stored == null || !stored.startsWith(_prefix)) return null;
    final rest = stored.substring(_prefix.length);
    final split = rest.indexOf('/');
    if (split < 1 || split + 1 >= rest.length) return null;
    return ServerVoice(rest.substring(0, split), rest.substring(split + 1));
  }

  String get stored => '$_prefix$speaker/$voice';
}

final _words = RegExp(r'\S+');

({int start, int end})? wordAt(String text, double fraction) {
  final at = (text.length * fraction).floor();
  RegExpMatch? word;
  for (final next in _words.allMatches(text)) {
    if (word != null && next.start > at) break;
    word = next;
  }
  return word == null ? null : (start: word.start, end: word.end);
}
