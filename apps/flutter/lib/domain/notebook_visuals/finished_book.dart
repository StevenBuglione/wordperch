import 'book_map.dart';
import 'note_source.dart';

class Statement {
  const Statement(this.words, {this.sources = const [], this.mine = false});
  final String words;
  final List<NoteSource> sources;
  final bool mine;

  bool get stands => words.trim().isNotEmpty && (mine || sources.isNotEmpty);
}

class Wondered {
  const Wondered(this.id, this.question, {this.answer});
  final String id;
  final Statement question;
  final Statement? answer;
}

class ChangedMind {
  const ChangedMind(this.id, this.about, this.before, this.after);
  final String id, about;
  final Statement before, after;
}

class BookMeeting {
  const BookMeeting(this.id, this.book, this.title, this.how);
  final String id, book, title;
  final Statement how;
}

class FinishedBook {
  const FinishedBook._({
    required this.notes,
    required this.made,
    required this.map,
    required this.wondered,
    required this.changed,
    required this.meets,
  });

  factory FinishedBook({
    required int notes,
    List<Statement> made = const [],
    BookMap? map,
    List<Wondered> wondered = const [],
    List<ChangedMind> changed = const [],
    List<BookMeeting> meets = const [],
  }) {
    final questions = [
      for (final one in wondered)
        if (one.question.stands)
          if (one.answer?.stands ?? true)
            one
          else
            Wondered(one.id, one.question),
    ];
    return FinishedBook._(
      notes: notes,
      made: made.where((one) => one.stands).toList(),
      map: map ?? BookMap(const [], const []),
      wondered: [
        ...questions.where((one) => one.answer != null),
        ...questions.where((one) => one.answer == null),
      ],
      changed: changed
          .where((one) => one.before.stands && one.after.stands)
          .toList(),
      meets: meets.where((one) => one.how.stands).toList(),
    );
  }

  final int notes;
  final List<Statement> made;
  final BookMap map;
  final List<Wondered> wondered;
  final List<ChangedMind> changed;
  final List<BookMeeting> meets;

  bool get sparse => notes < 5;
}

enum FinishedPart { made, map, wondered, changed, meets }

enum FinishedRow { made, map, heading, wondered, changed, meets, more }

typedef FinishedLine = ({FinishedPart part, FinishedRow row, int at});

List<FinishedLine> finishedLines(FinishedBook book, Set<FinishedPart> opened) {
  const brief = {
    FinishedPart.made: 3,
    FinishedPart.wondered: 4,
    FinishedPart.changed: 3,
    FinishedPart.meets: 3,
  };
  final lines = <FinishedLine>[];
  void add(FinishedPart part, FinishedRow row, int count) {
    if (count == 0) return;
    if (part != FinishedPart.made) {
      lines.add((part: part, row: FinishedRow.heading, at: 0));
    }
    final few = brief[part]!;
    final cut = count > few + 1;
    final shown = cut && !opened.contains(part) ? few : count;
    for (var i = 0; i < shown; i++) {
      lines.add((part: part, row: row, at: i));
    }
    if (cut) lines.add((part: part, row: FinishedRow.more, at: count));
  }

  add(FinishedPart.made, FinishedRow.made, book.made.length);
  if (!book.map.isEmpty) {
    lines.add((part: FinishedPart.map, row: FinishedRow.map, at: 0));
  }
  add(FinishedPart.wondered, FinishedRow.wondered, book.wondered.length);
  add(FinishedPart.changed, FinishedRow.changed, book.changed.length);
  add(FinishedPart.meets, FinishedRow.meets, book.meets.length);
  return lines;
}
