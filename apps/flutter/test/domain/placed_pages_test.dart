import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/placed_pages.dart';

const _size = 50;

class _Shelf {
  _Shelf(this.books, {bool placed = true}) {
    pages.placed = placed;
    put((at: null, cursor: null));
  }
  int books;
  final pages = PlacedPages<int>((book) => '$book');
  final asked = <PageAsk>[];

  void put(PageAsk ask) {
    asked.add(ask);
    if (ask.cursor == null && ask.at == null) pages.total = books;
    final from = switch (ask.cursor) {
      final cursor? => int.parse(cursor),
      null => ask.at ?? 0,
    };
    final to = (from + _size).clamp(0, books);
    pages.put(ask, [
      for (var i = from; i < to; i++) i,
    ], to < books ? '$to' : null);
  }

  void fill(int here) {
    for (var i = 0; i < 40; i++) {
      final ask = pages.wants(here, ahead: 140, behind: 48);
      if (ask == null) return;
      put(ask);
    }
    fail('It never had enough');
  }

  void right(int from, int to) {
    for (var i = from; i < to; i++) {
      expect(pages.at(i), i);
    }
  }
}

void main() {
  test('a jump reads only what is near where it lands', () {
    final shelf = _Shelf(6300)..fill(0);
    final before = shelf.asked.length;
    shelf.fill(4000);
    expect(shelf.asked.length - before, lessThanOrEqualTo(5));
    expect(shelf.asked[before].at, 3988);
    shelf.right(3952, 4140);
    expect(shelf.pages.at(2000), isNull);
    expect(shelf.pages.count, 6300);
  });

  test('walking on from a jump goes by cursor and joins what is there', () {
    final shelf = _Shelf(1000)..fill(0);
    shelf
      ..fill(400)
      ..fill(200)
      ..fill(300);
    shelf.right(0, 540);
    expect(shelf.pages.held, greaterThanOrEqualTo(540));
    final before = shelf.asked.length;
    shelf.fill(250);
    expect(shelf.asked, hasLength(before));
  });

  test('the end is reached and never asked for again', () {
    final shelf = _Shelf(1000)..fill(990);
    shelf.right(942, 1000);
    final before = shelf.asked.length;
    shelf.fill(999);
    expect(shelf.asked, hasLength(before));
  });

  test('a list that got shorter ends where the books do', () {
    final shelf = _Shelf(1000);
    shelf
      ..books = 700
      ..fill(900);
    expect(shelf.pages.count, lessThanOrEqualTo(888));
    shelf.fill(shelf.pages.count - 1);
    shelf.fill(shelf.pages.count - 1);
    shelf.fill(690);
    expect(shelf.pages.count, 700);
  });

  test('without places it reads on in order and skips what it has', () {
    final pages = PlacedPages<int>((book) => '$book')
      ..total = 9
      ..put((at: null, cursor: null), [1, 2, 3], 'a');
    expect(pages.wants(500, ahead: 140), (at: null, cursor: 'a'));
    pages.put((at: null, cursor: 'a'), [3, 4], 'b');
    expect([for (var i = 0; i < 5; i++) pages.at(i)], [1, 2, 3, 4, null]);
    expect(pages.count, 9);
    pages.put((at: null, cursor: 'b'), [5], null);
    expect(pages.count, 5);
    expect(pages.wants(500, ahead: 140), isNull);
  });

  test('an empty list is read once', () {
    for (final placed in [true, false]) {
      final shelf = _Shelf(0, placed: placed)..fill(0);
      expect(shelf.asked, hasLength(1));
      expect(shelf.pages.isEmpty && shelf.pages.ended, isTrue);
    }
  });
}
