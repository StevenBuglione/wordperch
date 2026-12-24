import 'catch_up.dart';

class BookDoubt {
  const BookDoubt({
    required this.asks,
    required this.from,
    required this.sides,
    required this.settled,
  });
  final String asks;
  final BookLine from, settled;
  final List<DoubtSide> sides;
}

class DoubtSide {
  const DoubtSide(this.says, this.comesBack);
  final String says, comesBack;
}

class DoubtAsking {
  const DoubtAsking({this.passed = 0, this.stopped = false});
  final int passed;
  final bool stopped;

  static const _enough = 3;

  bool get asks => !stopped && passed < _enough;

  DoubtAsking get turnedPast =>
      DoubtAsking(passed: passed + 1, stopped: stopped);
  DoubtAsking get answered => DoubtAsking(stopped: stopped);
  DoubtAsking get stop => const DoubtAsking(stopped: true);
}

bool comesBack(BookDoubt doubt, {required int? side, required int finished}) =>
    side != null && finished >= doubt.settled.chapter;
