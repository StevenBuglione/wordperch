class FocusTurn {
  const FocusTurn({
    required this.section,
    required this.lengths,
    required this.title,
    this.label,
    this.heading,
    this.minutes,
    this.waits = false,
    this.canLookBack = false,
    this.ending = false,
  });
  final int section;
  final List<int> lengths;
  final String title;
  final String? label, heading;
  final int? minutes;
  final bool waits, canLookBack, ending;

  static const patience = Duration(seconds: 8);
}

class FocusStretch {
  static const limit = 3;
  int _untouched = 0;

  void touched() => _untouched = 0;

  bool finishedChapter() => ++_untouched > limit;
}

int openingAfterTitle(String text, String title) {
  final wanted = title.trim();
  final start = text.length - text.trimLeft().length;
  if (wanted.isEmpty || text.length <= start + wanted.length) return 0;
  final head = text.substring(start, start + wanted.length);
  if (head.toLowerCase() != wanted.toLowerCase()) return 0;
  final rest = text.substring(start + wanted.length);
  if (!rest.startsWith(RegExp(r'\s*\n'))) return 0;
  final body = rest.trimLeft();
  return body.isEmpty ? 0 : text.length - body.length;
}

double focusEase(int step, {int over = 9, double slowest = 2}) {
  if (step >= over) return 1;
  final left = 1 - step / over;
  return 1 + (slowest - 1) * left * left;
}
