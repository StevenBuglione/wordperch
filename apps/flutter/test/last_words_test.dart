import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/last_words.dart';

void main() {
  test('the words read last leave out the chapter they stand under', () {
    expect(
      lastWords('Chapter 3 It is a truth universally acknowledged.', [
        'Chapter 3',
        '4 minutes to go',
      ]),
      'It is a truth universally acknowledged.',
    );
    expect(
      lastWords('Chapter 31 begins at sea.', ['Chapter 3']),
      'Chapter 31 begins at sea.',
    );
    expect(lastWords('Chapter 3', ['Chapter 3']), 'Chapter 3');
  });

  test('a sentence never stops at a title before a name', () {
    expect(
      lastWords('He was among those who waited on Mr.', const []),
      'He was among those who waited on…',
    );
    expect(lastWords('So said Mr. Bennet.', const []), 'So said Mr. Bennet.');
  });
}
