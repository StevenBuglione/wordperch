import 'package:flutter/foundation.dart';

enum HomeState { fine, update, trouble, fresh }

enum Night { kept, missed, before }

enum Gift { voice, music, ask }

@immutable
class HomeFacts {
  const HomeFacts({
    required this.now,
    required this.name,
    required this.state,
    required this.people,
    required this.libraries,
    required this.nights,
    required this.gifts,
    this.invited = const [],
    this.version = '0.4.2',
    this.newer,
    this.problems = 0,
  });

  final DateTime now;
  final String name, version;
  final HomeState state;
  final List<String> people, invited;
  final Map<String, int> libraries;
  final List<Night> nights;
  final List<Gift> gifts;
  final String? newer;
  final int problems;

  int get books => libraries.values.fold(0, (sum, books) => sum + books);
  bool get backedUp => nights.contains(Night.kept);
  bool get late => now.hour >= 21 || now.hour < 5;

  HomeFacts at(DateTime now, {HomeState? state, String? newer}) => HomeFacts(
    now: now,
    name: name,
    state: state ?? this.state,
    people: people,
    libraries: libraries,
    nights: nights,
    gifts: gifts,
    invited: invited,
    version: version,
    newer: newer ?? this.newer,
    problems: problems,
  );

  static const _sevenKept = [
    Night.kept,
    Night.kept,
    Night.kept,
    Night.kept,
    Night.kept,
    Night.kept,
    Night.kept,
  ];

  static final day = HomeFacts(
    now: DateTime(2026, 3, 28, 10, 40),
    name: 'Rosewood Library',
    state: HomeState.fine,
    people: const ['Nora', 'Theo', 'Imani', 'Jonas', 'Wren'],
    invited: const ['Pia'],
    libraries: const {'Family books': 912, 'Comics': 372},
    nights: _sevenKept,
    gifts: const [Gift.ask, Gift.voice, Gift.music],
  );
  static final night = day.at(DateTime(2026, 3, 28, 22, 52));
  static final update = day.at(
    DateTime(2026, 3, 28, 17, 24),
    state: HomeState.update,
    newer: '0.5.0',
  );
  static final trouble = HomeFacts(
    now: DateTime(2026, 3, 28, 8, 12),
    name: day.name,
    state: HomeState.trouble,
    people: day.people,
    invited: day.invited,
    libraries: day.libraries,
    nights: const [
      Night.kept,
      Night.kept,
      Night.kept,
      Night.kept,
      Night.kept,
      Night.kept,
      Night.missed,
    ],
    gifts: day.gifts,
  );
  static final fresh = HomeFacts(
    now: DateTime(2026, 3, 28, 6, 34),
    name: day.name,
    state: HomeState.fresh,
    people: const ['Nora'],
    libraries: const {},
    nights: const [
      Night.before,
      Night.before,
      Night.before,
      Night.before,
      Night.before,
      Night.before,
      Night.before,
    ],
    gifts: const [],
  );
  static final all = {
    'day': day,
    'night': night,
    'update': update,
    'trouble': trouble,
    'fresh': fresh,
  };
}

String counted(int count, String one, String many) =>
    '${grouped(count)} ${count == 1 ? one : many}';

String grouped(int count) => '$count'.replaceAllMapped(
  RegExp(r'(\d)(?=(\d{3})+$)'),
  (match) => '${match[1]},',
);
