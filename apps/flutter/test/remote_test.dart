import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/models.g.dart' as wire;
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/progress.dart';
import 'package:wordperch_playground/data/remote.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/reader/remote_screen.dart';
import 'package:wordperch_playground/reader/tv_link.dart';
import 'package:wordperch_playground/reader/tv_places.dart';

import 'reader_ui_test.dart' show fixture;

final book = CatalogBook.fromJson({
  'id': 'test',
  'title': 'The Lantern',
  'library': 'Stories',
});
const sample = {
  'deviceId': 'tv',
  'device': 'Living room',
  'bookId': 'test',
  'live': true,
  'mode': 'pages',
  'title': 'The Lantern',
  'chapter': 'Chapter 1',
  'href': 'a',
  'offset': 0,
  'passageStart': 0,
  'passageEnd': 6,
  'passage': 'A book',
};
http.Response reply(Json data) => http.Response(jsonEncode(data), 200);

void main() {
  test('unreachable or idle screens have no readable or writable passage', () {
    for (final change in [
      {'live': false},
      {'mode': 'home'},
    ]) {
      final state = RemoteNow({...sample, ...change});
      expect(state.reading, isFalse);
      expect(state.anchored, isFalse);
    }
    expect(RemoteNow({...sample, 'passageStart': null}).anchored, isFalse);
  });
  testWidgets(
    'one display link routes only current, visible commands and never ships passage text',
    (t) async {
      final reports = <Json>[];
      final actions = <String>[];
      final api = fixture(
        tv: true,
        intercept: (request) async {
          if (!request.url.path.endsWith('/now')) return null;
          reports.add(jsonDecode(request.body) as Json);
          final commands = [
            for (final a in actions) {'id': 'id', 'action': a},
          ];
          actions.clear();
          return reply({'commands': commands});
        },
      );
      final opened = <String>[];
      final link = TvLink(api, (id) async => opened.add(id));
      actions.add('open:test');
      await link.report();
      expect(opened, ['test']);
      expect(reports.single, {'mode': 'home'});
      final reader = await ReadingSession.open(
        api,
        'u',
        'test',
        null,
        book: book,
      );
      var visible = true, turns = 0, playing = false;
      reader.turnPage = (next) => turns += next ? 1 : -1;
      link.attach(reader, () => visible);
      actions.addAll(['next', 'play']);
      await link.report();
      expect(turns, 1);
      expect(reports.last.containsKey('passage'), isFalse);
      expect(reader.playing, isFalse);
      reader.seek(12);
      visible = false;
      actions.add('previous');
      await link.report();
      expect(turns, 1);
      visible = true;
      reader.mode(true);
      expect(reader.playing, isFalse);
      actions.addAll(['play', 'play']);
      await link.report();
      expect(reader.playing, isTrue);
      actions.add('pause');
      await link.report();
      expect(reader.playing, isFalse);
      reader.listen();
      reader.setNarration = (value) => playing = value;
      reader.narrating = () => playing;
      actions.add('play');
      await link.report();
      expect(playing, isTrue);
      actions.add('pause');
      await link.report();
      expect(playing, isFalse);
      link.detach(reader);
      await link.report();
      expect(reports.last, {'mode': 'home'});
      reader.dispose();
      link.dispose();
      await t.pump();
    },
  );

  testWidgets('TV saves a settled turn and offers a further checkpoint once', (
    t,
  ) async {
    final put = <Json>[];
    var remote = 0, offers = 0;
    final api = fixture(
      tv: true,
      intercept: (r) async {
        if (!r.url.path.endsWith('/progress')) return null;
        if (r.method == 'GET') {
          if (remote == 0) return http.Response('', 204);
          return reply({'href': 'a', 'revision': 2, 'offset': remote});
        }
        put.add(jsonDecode(r.body) as Json);
        return reply({
          'saved': true,
          'checkpoint': {
            'href': 'a',
            'offset': put.last['offset'],
            'revision': 1,
          },
        });
      },
    );
    final reader = await ReadingSession.open(
      api,
      'u',
      'test',
      null,
      book: book,
    );
    reader.mode(false);
    final save = TvPlaces(reader, () => true, () async {
      offers++;
    });
    reader.seek(10);
    await t.pump(const Duration(seconds: 1));
    reader.seek(35);
    await t.pump(const Duration(milliseconds: 1499));
    expect(put, isEmpty);
    await t.pump(const Duration(milliseconds: 2));
    expect(put.single['offset'], 35);
    remote = 506;
    await save.persist(compare: true);
    expect(offers, 1);
    expect(reader.journal.conflicted, isTrue);
    await reader.useRemote();
    expect(reader.offset, 506);
    expect(reader.journal.revision, 2);
    expect(
      reader.ahead(
        checkpoint(
          wire.Checkpoint.fromJson({'href': 'a', 'offset': 906, 'revision': 3}),
        ),
      ),
      isFalse,
    );
    save.dispose();
    reader.dispose();
    await t.pump();
  });

  for (final d in Display.values.where((d) => !d.couch)) {
    testWidgets('remote commands and a stable passage on ${d.name}', (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      var current = sample;
      Json? made;
      final api = fixture(
        intercept: (r) async {
          if (r.url.path.endsWith('/now')) return reply(current);
          if (r.method == 'POST' && r.url.path.endsWith('/notes')) {
            made = jsonDecode(r.body) as Json;
            return reply({...made!, 'bookId': 'test'});
          }
          return null;
        },
      );
      final session = LibrarySession(
        Access(api, browser: false),
        await Accounts(api).me(),
      );
      await t.pumpWidget(
        MaterialApp(home: RemoteScreen(session, 'tv', 'Living room')),
      );
      await t.pumpAndSettle();
      expect(find.text('Ask about this'), findsOneWidget);
      final begin = find.text('Save a note');
      await t.ensureVisible(begin);
      await t.pumpAndSettle();
      await t.tap(begin);
      await t.pumpAndSettle();
      await t.enterText(find.byType(TextField), 'Chapter one');
      current = {
        ...sample,
        'passage': 'other text',
        'passageStart': 420,
        'passageEnd': 430,
      };
      await t.pump(const Duration(seconds: 3));
      final submit = find.text('Save note');
      await t.ensureVisible(submit);
      await t.pumpAndSettle();
      await t.tap(submit);
      await t.pumpAndSettle();
      expect(made?['quote'], 'A book');
      expect(made?['start'], 0);
      expect(made?['chapter'], 1);
      await t.pumpWidget(const SizedBox.shrink());
      session.dispose();
    });
  }
}
