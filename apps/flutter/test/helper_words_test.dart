import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/helpers.dart';
import 'package:wordperch_playground/domain/helper_words.dart';

const _turn = HelperTurn(
  place: 'choices.shelf',
  title: 'Which collection',
  now: '',
  kind: HelperTurnKind.collection,
  options: [],
);

void main() {
  test('a short choice stays on one line and a long one may break', () {
    expect(
      heldTogether(const HelperWord(text: '4:00 PM', turn: _turn)),
      '4:00\u00a0PM',
    );
    expect(
      heldTogether(
        const HelperWord(text: 'which collection now?', turn: _turn),
      ),
      'which collection now?',
    );
    expect(heldTogether(const HelperWord(text: 'at night')), 'at night');
  });

  test('changes keep their order, and the same word changed twice is one', () {
    var changes = changedTo(const [], 'day', 'friday');
    changes = changedTo(changes, 'day', 'monday');
    changes = changedTo(changes, 'time', '18:00');
    changes = changedTo(changes, 'day', 'sunday');
    expect(
      [for (final change in changes) (change.place, change.value)],
      [('day', 'monday'), ('time', '18:00'), ('day', 'sunday')],
    );
  });

  test('a time goes to the wheel and back', () {
    expect(clockOf('07:05'), (7, 5));
    expect(clockValue(DateTime(2000, 1, 1, 7, 5)), '07:05');
    expect(clockOf('nonsense'), (9, 0));
  });
}
