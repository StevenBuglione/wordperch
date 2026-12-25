import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/record_search.dart';

void main() {
  test('a title goes with its author', () {
    final wanted = RecordSearch.of(' Poems ', ' W. B. Yeats ')!;
    expect(wanted.title, 'Poems');
    expect(wanted.author, 'W. B. Yeats');
    expect(wanted.isbn, isNull);
    expect(RecordSearch.of('Poems', ' ')!.author, isNull);
    expect(RecordSearch.of('  ', 'Yeats'), isNull);
  });

  test('a number in a title stays a title', () {
    for (final title in ['1984', '2001', '11/22/63', 'Catch-22']) {
      expect(RecordSearch.of(title, '')!.title, title);
    }
  });

  test('an ISBN is known however it is typed', () {
    for (final (typed, number) in [
      ('978-0-306-40615-7', '9780306406157'),
      ('9780306406157', '9780306406157'),
      ('0 306 40615 2', '0306406152'),
      ('0-8044-2957-x', '080442957X'),
    ]) {
      final wanted = RecordSearch.of(typed, 'Someone')!;
      expect(wanted.isbn, number, reason: typed);
      expect(wanted.title, isNull);
      expect(wanted.author, isNull);
    }
  });

  test('a mistyped ISBN is not asked about', () {
    for (final typed in ['978-0-306-40615-8', '978030640615', '0306406153']) {
      expect(RecordSearch.of(typed, ''), isNull, reason: typed);
      expect(RecordSearch.looksLikeIsbn(typed), isTrue);
    }
  });
}
