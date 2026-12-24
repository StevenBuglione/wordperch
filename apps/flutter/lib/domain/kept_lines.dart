import 'catch_up.dart';

class KeptLine {
  const KeptLine(this.line, {required this.since, this.seen = 0});
  final BookLine line;
  final Duration since;
  final int seen;

  static const _waits = [Duration(days: 4), Duration(days: 14)];

  bool get due => seen < _waits.length && since >= _waits[seen];
}

const mostKeptAtOnce = 3;

List<KeptLine> dueLines(List<KeptLine> lines) => ([
  for (final line in lines)
    if (line.due) line,
]..sort((a, b) => b.since.compareTo(a.since))).take(mostKeptAtOnce).toList();

int coverFrom(String words) {
  final spaces = [
    for (final space in RegExp(r'\s+').allMatches(words)) space.end,
  ];
  if (spaces.length < 3) return 0;
  final breaks = [
    for (final pause in RegExp(r'[,;:]\s+').allMatches(words)) pause.end,
  ].where((at) => at > words.length * .4 && at < words.length * .8);
  if (breaks.isNotEmpty) return breaks.last;
  return spaces.lastWhere(
    (at) => at <= words.length * .6,
    orElse: () => spaces.first,
  );
}
