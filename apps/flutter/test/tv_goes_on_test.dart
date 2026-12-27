import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/data/remote.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/mini_player.dart';
import 'package:wordperch_playground/reader/remote/desk.dart';
import 'package:wordperch_playground/reader/workspace.dart';

import 'support/evening.dart';
import 'support/kept_book.dart';
import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  final other = CatalogBook.fromJson(const {
    'id': '2',
    'title': 'The Lantern',
    'library': '1',
  });

  RemoteNow den({required bool waits}) => RemoteNow({
    'deviceId': 'den',
    'device': 'Den TV',
    'live': true,
    'mode': 'home',
    'can': ['open', if (waits) 'goes-on'],
  });

  for (final (what, plays, waits, sent) in [
    ('was playing goes on', true, true, 'listen:on'),
    ('was paused waits', false, true, 'listen'),
    ('was playing goes on on an older TV', true, false, 'listen'),
    ('was paused stays silent on an older TV', false, false, null),
  ]) {
    testWidgets('a book that $what', (tester) async {
      final asked = <String>[];
      await evening(
        tester,
        replies: {
          'POST devices/den/commands': (http.BaseRequest request) {
            final body = jsonDecode((request as http.Request).body) as Json;
            asked.add('${body['action']}');
            return http.Response('', 202);
          },
        },
        (evening) async {
          await keepListening(evening.tour);
          final session =
              (tester.state(find.byType(Workspace)) as dynamic).session
                  as LibrarySession;
          final item = tester.widget<MiniPlayer>(find.byType(MiniPlayer)).item;
          for (final book in [item.book, other]) {
            final settings = await ReadingSettings.open(
              book.id,
              reader: session.reader.id,
            );
            settings.chooseWay(ReadingWay.listen);
          }
          if (item.player.playing != plays) item.player.toggle();
          await evening.tour.settle(4);
          expect(item.player.playing, plays);

          final tv = den(waits: waits);
          await readOnTv(session, tv, other);
          expect(item.player.playing, plays);
          await readOnTv(session, tv, item.book);
          await evening.tour.settle(4);
          expect(item.player.playing, isFalse);

          final rested = waits ? 'open:2:listen' : 'open:2';
          expect(asked, [
            rested,
            ['open', item.book.id, ?sent].join(':'),
          ]);
        },
      );
    });
  }
}
