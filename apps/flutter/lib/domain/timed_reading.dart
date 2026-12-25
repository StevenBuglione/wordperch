import 'dart:convert';
import 'dart:typed_data';

typedef SpokenWord = ({int start, int end, int from, int to});
typedef SpokenAudio = ({Uint8List audio, String type, List<SpokenWord> words});

final _boundary = RegExp('boundary="?([^";]+)"?');

SpokenAudio? timedReading(Uint8List reply, String? type) {
  final boundary = _boundary.firstMatch(type ?? '')?[1];
  if (boundary == null) return null;
  final opening = ascii.encode('--$boundary');
  final audio = BytesBuilder(copy: false);
  final words = <SpokenWord>[];
  String? sound;
  var at = 0;
  while (_begins(reply, opening, at)) {
    at += opening.length;
    if (_begins(reply, const [0x2d, 0x2d], at)) {
      return sound == null || audio.isEmpty
          ? null
          : (audio: audio.takeBytes(), type: sound, words: words);
    }
    final headEnd = _headEnd(reply, at);
    if (headEnd == null) return null;
    final head = latin1.decode(Uint8List.sublistView(reply, at, headEnd));
    final length = int.tryParse(_field(head, 'content-length') ?? '');
    at = headEnd + 4;
    if (length == null || length < 0 || at + length > reply.length) return null;
    final body = Uint8List.sublistView(reply, at, at + length);
    if (_field(head, 'content-type') == 'application/json') {
      final told = _told(body);
      if (told == null) return null;
      if (told['audio'] case final String kind) sound = kind;
      words.addAll(_words(told['words']));
    } else {
      audio.add(body);
    }
    at += length + 2;
  }
  return null;
}

final _readable = RegExp(r'[\p{L}\p{N}]', unicode: true);

List<SpokenWord> withoutGaps(List<SpokenWord> words, String text, int base) {
  if (words.isEmpty) return words;
  final whole = <SpokenWord>[];
  var place = base, time = 0;
  void fill(int end, int to) {
    if (place >= end || end > base + text.length) return;
    final between = text.substring(place - base, end - base);
    final first = between.indexOf(_readable);
    if (first < 0) return;
    whole.add((
      start: place + first,
      end: place + between.trimRight().length,
      from: time,
      to: to,
    ));
  }

  for (final word in words) {
    fill(word.start, word.from);
    whole.add(word);
    place = word.end;
    time = word.to;
  }
  fill(base + text.length, time);
  return whole;
}

SpokenWord? wordSpokenAt(List<SpokenWord> words, int at) {
  SpokenWord? spoken;
  for (final word in words) {
    if (word.from > at) break;
    spoken = word;
  }
  return spoken;
}

SpokenWord? wordSpokenAfter(List<SpokenWord> words, int at) =>
    words.where((word) => word.from > at).firstOrNull;

bool _begins(Uint8List bytes, List<int> wanted, int at) {
  if (at + wanted.length > bytes.length) return false;
  for (var i = 0; i < wanted.length; i++) {
    if (bytes[at + i] != wanted[i]) return false;
  }
  return true;
}

int? _headEnd(Uint8List bytes, int from) {
  const end = [0x0d, 0x0a, 0x0d, 0x0a], longest = 1024;
  for (var at = from; at < from + longest; at++) {
    if (at + end.length > bytes.length) return null;
    if (_begins(bytes, end, at)) return at;
  }
  return null;
}

String? _field(String head, String name) {
  for (final line in head.split('\r\n')) {
    final split = line.indexOf(':');
    if (split > 0 && line.substring(0, split).toLowerCase() == name) {
      return line.substring(split + 1).trim();
    }
  }
  return null;
}

Map<String, dynamic>? _told(Uint8List body) {
  try {
    final value = jsonDecode(utf8.decode(body));
    return value is Map<String, dynamic> ? value : null;
  } on FormatException {
    return null;
  }
}

Iterable<SpokenWord> _words(Object? told) sync* {
  if (told is! List) return;
  for (final word in told) {
    if (word case {
      'start': final int start,
      'end': final int end,
      'fromMs': final int from,
      'toMs': final int to,
    }) {
      yield (start: start, end: end, from: from, to: to);
    }
  }
}
