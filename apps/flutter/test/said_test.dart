import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/front/couch/said.dart';

const _text =
    'Chapter One\n\nThe ferry was late again, and nobody seemed to mind. '
    'Mara counted the ropes twice.\n\n“Somebody has to.” She held up the rope.';

void main() {
  test('the sentence at the saved place and the one before it', () {
    final at = _text.indexOf('counted');
    final said = sentenceAt(_text, at);
    expect(said?.line, 'Mara counted the ropes twice.');
    expect(said?.before, endsWith('nobody seemed to mind.'));
  });
  test('a place at the very start and past the end', () {
    expect(sentenceAt(_text, 0)?.line, startsWith('The ferry was late'));
    expect(sentenceAt(_text, _text.length), isNull);
    expect(sentenceAt('', 0), isNull);
  });
}
