import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/location.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/data/shelf_repository.dart';
import 'package:wordperch_playground/domain/home_rows.dart';
import 'package:wordperch_playground/domain/reading_pace.dart';
import 'package:wordperch_playground/domain/shelf_draft.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';

import 'library_test.dart' show click;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;
import 'support/tooltip.dart';

void main() {
  test(
    'device rows keep their stored ordering including hidden, missing and duplicate keys',
    () async {
      final saved = {
        'home.rows': 'recent,-upnext, also,unknown,upnext',
        'reader.wpm': '300',
        'reader.focusWpm': '400',
      };
      final writes = <String, String?>{};
      final state = await ReadingSettings.open(
        null,
        read: (keys) async => {
          for (final key in keys)
            if (saved.containsKey(key)) key: saved[key]!,
        },
        write: (m) async {
          writes.addAll(m);
        },
      );
      final rows = state.homeRows;
      expect(rows.layout.take(4), ['lead', 'personal', 'recent', 'also']);
      expect(rows.visible.length, HomeRows.labels.length);
      expect(rows.visible['upnext'], isFalse);
      expect(state.pace.wpm, 300);
      state.setPace(500);
      state.setHomeRows(
        rows.show('upnext', true).first('upnext').show('season', false),
      );
      expect(state.homeRows.layout.take(3), ['upnext', 'personal', 'recent']);
      expect(state.homeRows.layout.contains('lead'), isFalse);
      await Future<void>.delayed(Duration.zero);
      expect(writes['home.rows'], startsWith('upnext,recent,also,'));
      expect(writes['reader.wpm'], '500');
      expect(writes.containsKey('reader.focusWpm'), isFalse);
    },
  );
  test('reading time uses device pace, not Focus speed or speech rate', () {
    expect(ReadingPace.from('1').wpm, 250);
    expect(ReadingPace.from('400').minutes(401, null), 2);
    expect(ReadingPace.from('500').minutes(null, 4), 2);
    expect(
      const ReadingPace().remaining(
        [
          {'index': 1, 'href': 'a', 'words': 1000, 'length': 100},
          {'index': 2, 'href': 'b', 'words': 510},
        ],
        'a',
        50,
      ),
      (chapter: 2, book: 5),
    );
  });
  test(
    'smart rules round trip the stored shelf schema and cannot be shared',
    () {
      final d = ShelfDraft(true)
        ..name = ' A '
        ..shared = true
        ..home = true
        ..min = '0,5'
        ..max = '2'
        ..days = 30;
      d.selected['states']!.addAll(['reading', 'unread']);
      d.selected['libraries']!.addAll(['2', '1']);
      d.selected['authors']!.add('003');
      expect(d.problem, isNull);
      expect(d.input, {
        'name': 'A',
        'kind': 'smart',
        'shared': false,
        'home': true,
        'sort': 'added',
        'rules': {
          'minHours': .5,
          'maxHours': 2,
          'addedWithinDays': 30,
          'states': ['unread', 'reading'],
          'libraries': ['1', '2'],
          'authors': ['003'],
        },
      });
      expect(ShelfDraft(true, original: d.input).input, d.input);
      d.min = '3';
      expect(d.problem, isNotNull);
      d.min = 'NaN';
      expect(d.problem, isNotNull);
      d.min = '0';
      d.selected['genres']!.addAll(List.generate(51, (i) => i.toString()));
      expect(d.problem, isNotNull);
      final collection = ShelfDraft(false)
        ..name = 'B'
        ..shared = true;
      expect(collection.input.containsKey('rules'), isFalse);
      expect(collection.input['sort'], 'manual');
      expect(collection.input['shared'], isTrue);
    },
  );
  test(
    'list ids, shelf ordering and membership use distinct request bodies',
    () async {
      final sent = <http.Request>[];
      final repo = ShelfRepository(
        fixture(
          intercept: (r) async {
            sent.add(r);
            return http.Response('{"lists":[]}', 200);
          },
        ),
      );
      for (final id in [3, '003', 'x/a:b']) {
        await repo.updateList('b', list: {'id': id});
        expect(jsonDecode(sent.last.body), {'listId': id});
      }
      await repo.updateList('b', title: ' A ');
      expect(jsonDecode(sent.last.body), {'title': 'A'});
      await repo.updateList('b', list: {'id': 'x/a:b', 'has': true});
      expect(sent.last.method, 'DELETE');
      expect(sent.last.url.pathSegments.last, 'x/a:b');
      expect(sent.last.body, isEmpty);
      await repo.change('s', 'b', remove: true);
      expect(jsonDecode(sent.last.body), {
        'remove': ['b'],
      });
      await repo.order(['b', 'a'], shelf: 's');
      expect(sent.last.url.path, endsWith('/me/shelves/s/books/order'));
      expect(jsonDecode(sent.last.body), {
        'ids': ['b', 'a'],
      });
      await repo.order(['a'], upNext: true);
      expect(jsonDecode(sent.last.body), {
        'books': ['a'],
      });
      expect(
        ReaderLocation.parse('#/shelf/list/x%2Fa%3Ab').parts.last,
        'x/a:b',
      );
      expect(ReaderLocation.parse('#/shelf/upnext').id, 'upnext');
    },
  );
  test(
    'a paired display cannot create a collection or edit a reading list',
    () async {
      final repo = ShelfRepository(fixture(tv: true));
      await expectLater(repo.save({'name': 'TV'}), throwsUnsupportedError);
      await expectLater(
        repo.updateList('test', title: 'TV'),
        throwsUnsupportedError,
      );
    },
  );
  for (final d in Display.values) {
    testWidgets('Browse shared shelves and edit own rules on ${d.name}', (
      t,
    ) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      const shared = {
        'id': 'x',
        'kind': 'collection',
        'name': 'Favorites',
        'owner': 'Reader',
        'books': 1,
        'mine': false,
      };
      const mine = {
        'id': 'y',
        'kind': 'smart',
        'name': 'Mysteries',
        'home': true,
        'rules': {
          'genres': ['Mystery'],
        },
      };
      final previews = <Json>[];
      await t.pumpWidget(
        ReaderApplication(
          fixture(
            tv: d.couch,
            intercept: (r) async {
              final path = r.url.path;
              if (path.contains('shelves')) {
                expect(path.contains('/display/'), d.couch);
              }
              if (path.endsWith('/shelves')) {
                return http.Response(
                  jsonEncode({
                    'mine': [mine],
                    'shared': [shared],
                  }),
                  200,
                );
              }
              if (path.endsWith('/shelves/x')) {
                return http.Response(jsonEncode(shared), 200);
              }
              if (path.endsWith('/shelves/y')) {
                return http.Response(jsonEncode(mine), 200);
              }
              if (path.endsWith('/shelves/preview')) {
                previews.add(jsonDecode(r.body) as Json);
                return http.Response('{"books":1}', 200);
              }
              return null;
            },
          ),
        ),
      );
      await t.pumpAndSettle();
      await click(t, 'Library');
      await t.tap(materialTooltip('More filters'));
      await t.pumpAndSettle();
      await t.ensureVisible(find.text('Shelves'));
      await t.pumpAndSettle();
      await t.tap(find.text('Shelves'));
      await t.pumpAndSettle();
      expect(
        button('New smart shelf'),
        d.couch ? findsNothing : findsOneWidget,
      );
      await t.ensureVisible(find.text('Favorites'));
      await t.tap(find.text('Favorites'));
      await t.pumpAndSettle();
      expect(button('Edit'), findsNothing);
      expect(button('Delete'), findsNothing);
      await click(t, 'Back');
      await t.ensureVisible(find.text('Mysteries').last);
      await t.tap(find.text('Mysteries').last);
      await t.pumpAndSettle();
      expect(button('Edit'), d.couch ? findsNothing : findsOneWidget);
      if (!d.couch) {
        await click(t, 'Edit');
        await t.ensureVisible(find.text('EPUB'));
        await t.tap(find.text('EPUB'));
        await t.pumpAndSettle();
        await t.pump(const Duration(milliseconds: 400));
        expect(previews.last, {
          'genres': ['Mystery'],
          'formats': ['epub'],
        });
        await click(t, 'Back');
      }
      await t.pumpWidget(const SizedBox.shrink());
      await t.pumpAndSettle();
      expect(t.takeException(), isNull);
    });
  }
}
