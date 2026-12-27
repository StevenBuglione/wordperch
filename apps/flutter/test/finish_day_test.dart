import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/reader/finished_book.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/listening/play_book.dart';
import 'package:wordperch_playground/reader/workspace.dart';
import 'package:wordperch_playground/speech/music_output.dart';

import 'support/audiobook.dart';
import 'support/kept_sound.dart';
import 'support/phone_tour.dart';

int _now() => DateTime.now().millisecondsSinceEpoch ~/ 1000;

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> sentOnce(AudiobookServer server, ListeningPhone phone) async {
    final before = _now();
    server.away = false;
    await phone.downloads.sendPlaces();
    await phone.downloads.sendPlaces();
    final (:at, :finished) = server.marked.single;
    expect(finished, isTrue);
    expect(int.parse(at!), inInclusiveRange(before - 60, before));
  }

  for (final offline in [true, false]) {
    final how = offline ? 'opened offline' : 'cut off while it is open';
    testWidgets('a text finished in a library $how keeps its day', (
      tester,
    ) async {
      final server = AudiobookServer()..away = true;
      final phone = ListeningPhone(server);
      final session = LibrarySession(
        Access(server.api, browser: false),
        ReaderIdentity.fromJson({
          'id': 'alice',
          'name': 'A reader',
          'role': 'reader',
        }),
        offline: offline,
      )..downloads = phone.downloads;
      addTearDown(session.dispose);
      expect(await session.finish('book-1', over: true), isFalse);
      await phone.downloads.sendPlaces();
      expect(server.marked, isEmpty);
      await sentOnce(server, phone);
    });
  }

  for (final size in const [Size(402, 874), Size(1440, 900)]) {
    testWidgets(
      'a book finished without the server says so, ${size.width.round()} wide',
      (tester) async {
        final server = AudiobookServer();
        final phone = ListeningPhone(server);
        await PhoneTour.run(
          tester,
          screen: size,
          replies: {
            '*': (http.BaseRequest request) async {
              if (server.away) throw http.ClientException('away');
              return request.url.path.endsWith('/marks')
                  ? await server.answer(request as http.Request)
                  : null;
            },
          },
          (tour) async {
            final home = tester.state(find.byType(Workspace));
            final session = (home as dynamic).session as LibrarySession;
            session.downloads = phone.downloads;
            server.away = true;
            unawaited(
              finishBook(
                tour.context,
                session,
                CatalogBook.fromJson(const {
                  'id': 'test',
                  'title': 'Salt Roads',
                  'library': 'sample',
                }),
              ),
            );
            await tour.settle();
            const promise =
                'Your server can’t be reached right now. The book will be '
                'marked as finished, with today’s date, as soon as it can.';
            expect(find.text(promise), findsOneWidget);
            await tour.tap('Try again');
            expect(find.text(promise), findsOneWidget);
            await sentOnce(server, phone);
            await tour.tap('Try again');
            expect(find.text(promise), findsNothing);
            expect(find.text('Finished'), findsWidgets);
          },
        );
      },
    );
  }

  testWidgets('a recording heard to its end without the server keeps its day', (
    tester,
  ) async {
    final server = AudiobookServer(), ear = Ear();
    final phone = ListeningPhone(server);
    await runZoned(
      zoneValues: {MusicOutput: () => ear},
      () => PhoneTour.run(
        tester,
        screen: const Size(402, 874),
        replies: {
          '*': (http.BaseRequest request) async {
            final path = request.url.path;
            final ours =
                path.contains('/audiobooks/') || path.endsWith('/marks');
            return ours ? await server.answer(request as http.Request) : null;
          },
        },
        (tour) async {
          final session =
              (tester.state(find.byType(Workspace)) as dynamic).session
                  as LibrarySession;
          session.downloads = phone.downloads;
          unawaited(
            playBook(
              tour.context,
              session,
              CatalogBook.fromJson({
                'id': 'book-1',
                'title': 'The Night Ferry',
                'author': 'Mara Ellison',
                'library': 'Shelf',
                'recorded': true,
                'recording': {
                  'id': 'night-ferry',
                  'alone': true,
                  'playable': true,
                  'latest': false,
                },
              }),
            ),
          );
          await tour.settle(24);
          expect(session.heard.value?.playing, isTrue);
          ear.signal(MusicSignal.ended);
          await tour.settle(4);
          server.away = true;
          ear.signal(MusicSignal.ended);
          await tour.settle(24);
          expect(session.heard.value?.playing, isFalse);
          expect(server.marked, isEmpty);
          await sentOnce(server, phone);
        },
      ),
    );
  });
}
