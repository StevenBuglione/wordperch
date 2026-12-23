final _sentence = RegExp(r'[.?!…]["”»’)]*\s');
final _dust = RegExp(r'[^\p{L}\p{N}’-]', unicode: true);

String _bare(String word) => word.toLowerCase().replaceAll(_dust, '');

bool _alike(String a, String b) {
  if (a == b) return a.isNotEmpty;
  if (a.length < 5 || b.length < 5) return false;
  final (short, long) = a.length < b.length ? (a, b) : (b, a);
  return long.length - short.length <= 2 && long.startsWith(short);
}

Set<int> spokenEcho(String quote, String said, {int run = 3, int plain = 5}) {
  final ends = _sentence.allMatches(said);
  final now = ends.isEmpty ? 0 : ends.last.end;
  List<String> bare(String line) => [
    for (final word in line.split(RegExp(r'\s+')))
      if (_bare(word).isNotEmpty) _bare(word),
  ];
  final before = bare(said.substring(0, now));
  final earlier = before.length > 60
      ? before.sublist(before.length - 60)
      : before;
  final heard = [...earlier, ...bare(said.substring(now))];
  final given = [for (final word in quote.split(' ')) _bare(word)];
  final from = earlier.length;
  final lit = <int>{};
  for (var i = 0; i < given.length; i++) {
    for (var j = 0; j < heard.length; j++) {
      if (!_alike(given[i], heard[j])) continue;
      if (j >= from && given[i].length >= plain) lit.add(i);
      var same = 1;
      while (i + same < given.length &&
          j + same < heard.length &&
          _alike(given[i + same], heard[j + same])) {
        same++;
      }
      if (same < run || j + same <= from && j + same < heard.length) continue;
      lit.addAll([for (var k = 0; k < same; k++) i + k]);
    }
  }
  return lit;
}
