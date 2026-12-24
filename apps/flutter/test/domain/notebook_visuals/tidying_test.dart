import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/notebook_visuals/note_source.dart';
import 'package:wordperch_playground/domain/notebook_visuals/tidying.dart';

Scrap scrap(int i) =>
    Scrap('$i', 'scrap $i', NoteSource('$i', NoteOrigin.said));
TidiedNote note(String id, Set<String> from, [TidiedKind? kind]) =>
    TidiedNote(id: id, kind: kind ?? TidiedKind.idea, title: id, from: from);

void main() {
  test('every scrap is either shown or counted as waiting', () {
    for (var count = 0; count < 40; count++) {
      final scraps = [for (var i = 0; i < count; i++) scrap(i)];
      final notes = [
        for (var i = 0; i < count; i += 3) note('n$i', {'$i', '${i + 1}'}),
      ];
      final cast = TidyCast.of(scraps, notes);
      expect(cast.scraps.length, count < 6 ? count : 6);
      expect(cast.scraps.length + cast.waiting, count);
      expect(cast.groups, hasLength(cast.scraps.length));
    }
  });

  test('each of the first notes has a scrap to gather when it can', () {
    final scraps = [for (var i = 0; i < 30; i++) scrap(i)];
    final cast = TidyCast.of(scraps, [
      note('a', {for (var i = 0; i < 20; i++) '$i'}),
      note('b', {'21'}),
      note('c', {'29'}),
    ]);
    expect(cast.groups.toSet(), {0, 1, 2});
  });

  test('every shown scrap leaves once, before its note finishes rising', () {
    final scraps = [for (var i = 0; i < 12; i++) scrap(i)];
    final notes = [
      note('a', {'0', '1'}),
      note('b', {'2'}, TidiedKind.person),
      note('c', {'3', '4'}, TidiedKind.question),
      note('d', {'5'}),
    ];
    final cast = TidyCast.of(scraps, notes);
    final score = TidyScore.of(cast, notes.length);
    final leaving = [for (final act in score.acts) ...act.scraps];
    expect(leaving.toSet(), hasLength(leaving.length));
    expect(leaving, hasLength(cast.scraps.length + 1));
    var before = 0.0;
    for (final act in score.acts) {
      expect(act.start, greaterThanOrEqualTo(before));
      expect(act.rise, greaterThan(act.start));
      expect(act.rise + TidyScore.rise, lessThanOrEqualTo(score.length + .001));
      before = act.start;
    }
    expect(countTidied(notes, 12), (ideas: 3, questions: 1, scraps: 12));
  });

  test('nothing to tidy plays nothing', () {
    final score = TidyScore.of(TidyCast.of(const [], const []), 0);
    expect(score.acts, isEmpty);
    expect(score.length.isFinite, isTrue);
  });
}
