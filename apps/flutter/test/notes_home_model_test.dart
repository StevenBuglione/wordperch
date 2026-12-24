import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/notebook/journal.dart';

const told = {'text': 'The key was hers.', 'change': 'c1', 'page': 'p1'};

void main() {
  test('only the first notes ever say who wrote them', () {
    final first = NotebookHome.fromJson(const {
      'worthKnowing': {...told, 'first': true},
    });
    expect(first.worth!.first, isTrue);
    for (final later in [
      {...told, 'first': false},
      told,
    ]) {
      expect(
        NotebookHome.fromJson({'worthKnowing': later}).worth!.first,
        isFalse,
      );
    }
  });

  test('a rest is named only when the server gives a reason we know', () {
    NotesRest? rest(Object? reason) =>
        NotebookHome.fromJson({'resting': reason}).rest;
    expect(rest('daily'), NotesRest.daily);
    expect(rest('plan'), NotesRest.plan);
    expect(rest(null), isNull);
    expect(rest('something newer'), isNull);
  });
}
