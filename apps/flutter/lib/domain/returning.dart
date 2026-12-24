import 'catch_up.dart';

enum CatchUpAnswer { unasked, making, ready, none, failed }

class BookReturn {
  const BookReturn({
    required this.story,
    required this.answer,
    this.lastRead,
    this.read = Duration.zero,
    this.again = false,
  });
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

  bool get askable =>
      answer == CatchUpAnswer.unasked || answer == CatchUpAnswer.failed;
}
