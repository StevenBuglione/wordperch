import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/ui/couch/keypad_plan.dart';

List<String> _rows(String language) {
  final plan = KeypadPlan(
    digits: false,
    letters: ReaderStrings(language).keyboardLetters,
  );
  final rows = <int, String>{};
  for (final cap in plan.caps.where((cap) => cap.act == KeypadAct.write)) {
    rows[cap.row] = '${rows[cap.row] ?? ''}${cap.name}';
  }
  return rows.values.toList();
}

void main() {
  test('English letters stay where they were', () {
    expect(_rows('en'), ['abcdef', 'ghijkl', 'mnopqr', 'stuvwx', 'yz']);
  });

  test('ñ stands right after n in Spanish', () {
    expect(_rows('es'), ['abcdef', 'ghijkl', 'mnñopq', 'rstuvw', 'xyz']);
  });
}
