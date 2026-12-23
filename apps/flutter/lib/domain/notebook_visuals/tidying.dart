import 'dart:math' as math;

import 'note_source.dart';

class Scrap {
  const Scrap(this.id, this.words, this.source);
  final String id, words;
  final NoteSource source;

  @override
  bool operator ==(Object other) =>
      other is Scrap && other.id == id && other.words == words;
  @override
  int get hashCode => Object.hash(id, words);
}

enum TidiedKind { idea, person, question }

class TidiedNote {
  const TidiedNote({
    required this.id,
    required this.kind,
    required this.title,
    required this.from,
    this.about,
    this.linkedTo,
  });
  final String id, title;
  final TidiedKind kind;
  final Set<String> from;
  final String? about, linkedTo;

  @override
  bool operator ==(Object other) =>
      other is TidiedNote &&
      other.id == id &&
      other.kind == kind &&
      other.title == title &&
      other.about == about &&
      other.linkedTo == linkedTo &&
      other.from.length == from.length &&
      other.from.containsAll(from);
  @override
  int get hashCode => Object.hash(id, kind, title, about, linkedTo);
}

typedef TidyCount = ({int ideas, int questions, int scraps});

TidyCount countTidied(List<TidiedNote> notes, int scraps) => (
  ideas: notes.where((note) => note.kind != TidiedKind.question).length,
  questions: notes.where((note) => note.kind == TidiedKind.question).length,
  scraps: scraps,
);

class TidyCast {
  const TidyCast._(this.scraps, this.waiting, this.groups);

  factory TidyCast.of(
    List<Scrap> scraps,
    List<TidiedNote> notes, {
    int most = 6,
    int acts = 3,
  }) {
    final leading = notes.take(acts).toList();
    final home = <String, int>{};
    for (final (i, note) in leading.indexed) {
      for (final id in note.from) {
        home.putIfAbsent(id, () => i);
      }
    }
    final chosen = <String>{};
    for (var round = 0; chosen.length < most && round < most; round++) {
      for (var i = 0; i < leading.length && chosen.length < most; i++) {
        final own = [
          for (final scrap in scraps)
            if (home[scrap.id] == i) scrap.id,
        ];
        if (round < own.length) chosen.add(own[round]);
      }
    }
    for (final scrap in scraps) {
      if (chosen.length >= math.min(most, scraps.length)) break;
      chosen.add(scrap.id);
    }
    final shown = [
      for (final scrap in scraps)
        if (chosen.contains(scrap.id)) scrap,
    ];
    final last = math.max(0, leading.length - 1);
    return TidyCast._(shown, scraps.length - shown.length, [
      for (final scrap in shown) home[scrap.id] ?? last,
    ]);
  }

  final List<Scrap> scraps;
  final int waiting;
  final List<int> groups;
}

typedef Act = ({double start, double rise, List<int> scraps});

class TidyScore {
  TidyScore._(this.acts, this.length);

  factory TidyScore.of(TidyCast cast, int notes) {
    final acts = <Act>[];
    var at = .24;
    final count = math.min(notes, 3);
    for (var i = 0; i < count; i++) {
      final own = [
        for (final (scrap, group) in cast.groups.indexed)
          if (group == i) scrap,
        if (i == count - 1 && cast.waiting > 0) cast.scraps.length,
      ];
      final gathered = own.isEmpty ? .16 : .54 + (own.length - 1) * gap;
      acts.add((start: at, rise: at + gathered, scraps: own));
      at += gathered + .46;
    }
    final late = math.max(0, notes - count) * lag;
    return TidyScore._(acts, at + .5 + late);
  }

  static const gap = .10, fly = .76, rise = .75, lag = .09;

  final List<Act> acts;
  final double length;
}
