import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/loaded_pages.dart';

typedef Row = ({String id, int read});

void main() {
  List<Row> rows(int from, int count, {int read = 0}) => [
    for (var i = from; i < from + count; i++) (id: '$i', read: read),
  ];

  LoadedPages<Row> shelf() => LoadedPages<Row>((row) => row.id)
    ..add(null, rows(0, 30))
    ..add('two', rows(30, 30))
    ..add('three', rows(60, 30));

  test('only the aged page on screen needs reading again', () {
    final pages = shelf();
    expect(pages.agedBetween(.4, .5), isNull);
    pages.age();
    expect(pages.agedBetween(.4, .5), 1);
    expect(pages.renew(1, rows(30, 30, read: 7)), isTrue);
    expect(pages.agedBetween(.4, .5), isNull);
    expect(pages.agedBetween(.4, .7), 2);
    expect(pages.items[29].read, 0);
    expect(pages.items[30].read, 7);
    expect(pages.items, hasLength(90));
  });

  test('a page whose books changed is not patched', () {
    final pages = shelf()..age();
    expect(pages.renew(1, rows(31, 30, read: 7)), isFalse);
    expect(pages.renew(1, rows(30, 29, read: 7)), isFalse);
    expect(pages.items.every((row) => row.read == 0), isTrue);
    expect(pages.agedBetween(.4, .5), 1);
  });

  test('a book that arrives twice is shown once and still renewed', () {
    final pages = LoadedPages<Row>((row) => row.id)
      ..add(null, rows(0, 30))
      ..add('two', rows(29, 30));
    expect(pages.items, hasLength(59));
    expect(pages.renew(1, rows(29, 30, read: 3)), isTrue);
    expect(pages.items[29].read, 3);
    expect(pages.items[30].id, '30');
  });
}
