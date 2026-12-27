import 'catch_up.dart';

enum CatchUpAnswer { unasked, making, ready, none, failed }

class BookReturn {
  const BookReturn({
    required this.story,
    required this.answer,
    this.lastRead,
    this.read = Duration.zero,
    this.again = false,
    this.stopped,
    this.linesTitle,
  });
  final StoppedAt? stopped;
  final String? linesTitle;
  final DateTime? lastRead;
  final Duration read;
  final bool again;
  final CatchUpAnswer answer;
  final CatchUp story;

  Duration awayAt(DateTime now) => switch (lastRead) {
    final last? when now.isAfter(last) => now.difference(last),
    _ => Duration.zero,
  };

  CatchUpSize sizeAt(DateTime now) => ReturnToBook(
    away: awayAt(now),
    read: read,
    opening: again ? BookOpening.reread : BookOpening.resumed,
  ).size;

  BookReturn get unanswered => BookReturn(
    story: story,
    answer: CatchUpAnswer.failed,
    lastRead: lastRead,
    read: read,
    again: again,
    stopped: stopped,
    linesTitle: linesTitle,
  );

  bool get askable =>
      answer == CatchUpAnswer.unasked || answer == CatchUpAnswer.failed;
}

typedef StoppedAt = ({String href, int offset, int? chapter});

class HomeReturn {
  const HomeReturn({
    required this.stopped,
    this.lastRead,
    this.read = Duration.zero,
    this.again = false,
    this.sentence,
  });
  final StoppedAt stopped;
  final DateTime? lastRead;
  final Duration read;
  final bool again;
  final String? sentence;

  Duration awayAt(DateTime now) => switch (lastRead) {
    final last? when now.isAfter(last) => now.difference(last),
    _ => Duration.zero,
  };

  bool showsAt(DateTime now) =>
      ReturnToBook(
        away: awayAt(now),
        read: read,
        opening: again ? BookOpening.reread : BookOpening.resumed,
      ).size ==
      CatchUpSize.leaf;
}
