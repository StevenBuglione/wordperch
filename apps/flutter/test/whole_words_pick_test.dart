import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/text_anchor.dart';

void main() {
  test('a selection cut through a word takes the whole word', () {
    const text = 'her mother resentfully, “since we’re not to visit.”';
    final picked = wholeWords(text, (
      start: text.indexOf('r resent'),
      end: text.indexOf('it.”'),
    ));
    expect(
      text.substring(picked.start, picked.end),
      'mother resentfully, “since we’re not to visit',
    );
  });

  test('a selection of whole words stays as it is', () {
    const text = 'one two three';
    expect(wholeWords(text, (start: 4, end: 7)), (start: 4, end: 7));
    expect(wholeWords(text, (start: 0, end: 13)), (start: 0, end: 13));
  });
}
