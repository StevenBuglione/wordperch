import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/experiments/app/destination.dart';
import 'package:wordperch_playground/experiments/books.dart';
import 'package:wordperch_playground/experiments/features/library/catalog_index.dart';
import 'package:wordperch_playground/experiments/features/library/search_model.dart';

void main() {
  late Session s;
  setUp(() => s = Session());
  tearDown(() => s.dispose());

  test('every reference destination has one durable name', () {
    final inventory =
        jsonDecode(
              File(
                '../../tests/fixtures/flutter/routes.json',
              ).readAsStringSync(),
            )
            as Map<String, dynamic>;
    final review = inventory['examples'] as Map<String, dynamic>;
    expect(
      review.values,
      unorderedEquals(Destination.values.map((e) => e.name)),
    );
    expect(Destination.admin.requiresAdmin, isTrue);
    expect(Destination.admin.personal, isTrue);
    expect(Destination.editor.personal, isTrue);
    expect(Destination.join.personal, isFalse);
  });
  test('full catalog and independent reading positions', () {
    expect(books.length, 69);
    expect(s.catalog.authors['Mae Linden'], hasLength(58));
    expect(s.catalog.order.toSet(), hasLength(books.length));
    expect(s.reading.progress(0), 93);
    expect(s.reading.alsoReading, [1, 3, 15]);
    s.choose(2);
    expect(s.reading.lastRead, 0);
    s.begin();
    s.word = 4;
    s.marked = true;
    s.choose(0);
    s.begin();
    expect(s.chapter, 6);
    expect(s.word, 0);
    s.choose(2);
    s.begin();
    expect(s.word, 4);
    expect(s.marked, isTrue);
    s.word = 2;
    expect(s.marked, isFalse);
    s.choose(0, 3);
    s.begin();
    expect(s.chapter, 3);
    expect(s.word, 0);
  });
  test('series order, next, mark finished and restore reading rank', () {
    final r = s.reading;
    final list = r.volumes('The North Line');
    expect(books[r.current(list)!].title, 'Signal Fire');
    expect(books[r.next(list, 15)!].title, 'Cold Iron');
    final receipt = r.finish(15)!;
    expect(r.finish(15), isNull);
    expect(r.current(list), 16);
    r.undo(receipt);
    expect(r.alsoReading, [1, 3, 15]);
    r.finish(15);
    r.begin(15);
    expect(r.at(15).word, 0);
    r.clear();
    expect(r.lastRead, isNull);
    expect(r.progress(0), 0);
    expect(r.current(list), list.first);
  });
  test('only unambiguous spelling suggestions, stable named results', () {
    final index = s.catalog;
    expect(index.search('Mae Linden').first.kind, Kind.author);
    expect(index.search('north line').first.kind, Kind.series);
    expect(index.search('nroth line'), isEmpty);
    expect(index.suggest('nroth line'), 'north line');
    expect(index.suggest('lnie nrth'), isNull);
    expect(index.suggest('map'), isNull);
    expect(index.search('north line book 3').first.title, 'Signal Fire');
    expect(
      index
          .search('North', seriesOnly: true)
          .every((h) => h.kind == Kind.series),
      isTrue,
    );
  });
  test('recall uses evidence and never invents a result', () {
    final query = s.recall.lookup;
    expect(query('What comes after Signal Fire?').single.title, 'Cold Iron');
    expect(query('What is next in the North Line?').single.title, 'Cold Iron');
    expect(
      query('The book about a lighthouse I read last winter').single.title,
      'The Last Light',
    );
    expect(query('unfinished'), hasLength(4));
    expect(query('podcasts'), hasLength(3));
    expect(query('audio'), hasLength(3));
    expect(query('something absent entirely'), isEmpty);
    expect(
      query('Jory').map((e) => e.kind),
      containsAll([Kind.person, Kind.passage]),
    );
    expect(query('handoff').where((e) => e.kind == Kind.passage), isEmpty);
    s.reading.clear();
    expect(
      query(
        'Jory',
      ).where((h) => h.kind == Kind.person || h.kind == Kind.passage),
      isEmpty,
    );
    expect(query('lighthouse last winter'), isEmpty);
  });
  test('recent terms, sort, private opt-in and reset', () {
    final search = s.search(false);
    for (final term in ['elm', 'Night', 'Tide', 'map', 'moon', 'night']) {
      search.type(term);
      search.submit();
    }
    expect(search.recent, ['night', 'moon', 'map', 'Tide']);
    s.create('Synthetic notebook', 'cinnabar');
    search.type('cinnabar');
    expect(search.hits, isEmpty);
    search.toggleNotes();
    expect(search.hits.single.kind, Kind.note);
    search.submit();
    expect(search.recent, isNot(contains('cinnabar')));
    final tv = s.search(true)
      ..toggleNotes()
      ..type('cinnabar')
      ..submit();
    expect(tv.includeNotes, isFalse);
    expect(tv.hits, isEmpty);
    expect(tv.recent, isEmpty);
    search.type('north');
    search.filter(Kind.book);
    search.sort(Ordering.title);
    expect(search.hits.first.title, 'Cold Iron');
    search.resetPrivate();
    expect(search.query, isEmpty);
    expect(search.recent, isEmpty);
    expect(search.includeNotes, isFalse);
    expect(search.scope, isNull);
  });
}
