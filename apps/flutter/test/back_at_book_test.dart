import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/films.dart';
import 'package:wordperch_playground/data/watching.dart';
import 'package:wordperch_playground/reader/finished_book.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/listening/heard_page.dart';
import 'package:wordperch_playground/reader/listening_dock.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/watch/open.dart';
import 'package:wordperch_playground/reader/watch/phone_film.dart';
import 'package:wordperch_playground/reader/workspace.dart';

import 'support/films.dart';
import 'support/music.dart';
import 'support/phone_tour.dart';
import 'support/reads_aloud.dart';
import 'support/recording.dart';

const _phone = Size(402, 874), _tablet = Size(834, 1194);
final _reading = find.byType(ReadingPage);

extension on PhoneTour {
  LibrarySession get room =>
      (tester.state(find.byType(Workspace, skipOffstage: false)) as dynamic)
              .session
          as LibrarySession;

  Future<void> openBook() async {
    await visit(['reader', 'test']);
    await settle(40);
  }

  Future<Recording> playOver() async {
    final recording = Recording(names: const ['Harbour'])..playing = true;
    expect(room.playRecording!(recording), isTrue);
    await settle(60);
    expect(recording.playing, isTrue);
    return recording;
  }

  Future<void> shrinkRecording() async {
    tester.widget<HeardPage>(find.byType(HeardPage)).minimize!();
    await settle(40);
  }

  Future<void> leaveTop(Finder page) async {
    Navigator.pop(tester.element(page));
    await settle(40);
  }
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final window in const [_phone, _tablet]) {
    testWidgets('an audiobook rests when the book is back at $window', (
      tester,
    ) async {
      final voice = Voice(tester);
      await PhoneTour.run(tester, screen: window, (tour) async {
        await tour.openBook();
        await tour.steps(['Reading mode', 'Listen']);
        final recording = await tour.playOver();
        await tour.shrinkRecording();
        expect(_reading.hitTestable(), findsOneWidget);
        expect(recording.playing, isFalse, reason: 'nothing could stop it');
        expect(recording.saves, greaterThan(0));
        expect(tour.room.heard.value, isNull);
        expect(voice.said, isEmpty);

        await tour.tap('Close book');
        expect(_reading, findsNothing);
        expect(recording.playing, isFalse);
        expect(tour.room.heard.value, isNull);
        final docked = tour.room.sounding.item.value;
        expect(docked?.heard, isFalse);
        expect(docked?.book.id, 'test');
        expect(find.text('The Night Ferry'), findsNothing);
      });
    });

    testWidgets('a film rests when the book is back at $window', (
      tester,
    ) async {
      final server = FilmServer()..remembers = true;
      await PhoneTour.run(tester, screen: window, replies: server.replies, (
        tour,
      ) async {
        final session = tour.room;
        final players = <PretendPlayer>[];
        session.films.player = () {
          final player = PretendPlayer();
          players.add(player);
          return player;
        };
        await tour.openBook();
        expect(_reading, findsOneWidget);
        final card = VideoCard.fromJson(server.card('lamp'));
        unawaited(openFilm(tour.context, session, card, (_) {}));
        await tour.settle(20);
        unawaited(playFilm(tour.context, session, card, (_) {}));
        await tour.settle(20);
        players.last.becomes(
          FilmState.playing,
          at: const Duration(minutes: 70),
        );
        await tour.settle(4);
        await tour.tap('Minimize');
        await tour.settle(20);
        expect(session.filmRun.value, isNotNull);
        expect(players.last.state, FilmState.playing);

        await tour.leaveTop(find.byType(PhoneFilm));
        expect(_reading.hitTestable(), findsOneWidget);
        expect(session.filmRun.value, isNull);
        expect(players.last.closed, isTrue, reason: 'nothing could stop it');
        expect(server.reports.last.$2['positionMs'], 70 * 60000);
      });
    });
  }

  testWidgets('music goes on under the book it belongs to', (tester) async {
    final outputs = <FakeOutput>[];
    await PhoneTour.run(
      tester,
      screen: _phone,
      music: RecordedMusic(step: 'on'),
      (tour) async {
        tour.room.music.makeOutput = () {
          final output = FakeOutput();
          outputs.add(output);
          return output;
        };
        await tour.openBook();
        final music = tester
            .widget<PageBody>(find.byType(PageBody))
            .reader
            .music!;
        if (!music.playing) music.toggle();
        await tour.settle(20);
        expect(music.playing, isTrue);
        tour.start(
          Navigator.of(
            tour.context,
          ).push(MaterialPageRoute<Object>(builder: (_) => const _Over())),
        );
        await tour.settle(20);
        await tour.leaveTop(find.byType(_Over));
        expect(_reading.hitTestable(), findsOneWidget);
        expect(music.playing, isTrue);
        expect(outputs.last.playing, isTrue);
      },
    );
  });

  for (final tv in [true, false]) {
    testWidgets(
      'an audiobook goes on while the book under it closes, ${tv ? 'TV' : 'phone'}',
      (tester) async {
        final slow = Completer<void>();
        final held = <String>[];
        Future<http.Response?> hold(http.BaseRequest asked) async {
          if (asked.method == 'PUT' && asked.url.path.endsWith('/progress')) {
            held.add(asked.url.path);
            await slow.future;
          }
          return null;
        }

        await PhoneTour.run(
          tester,
          screen: tv ? const Size(1920, 1080) : _phone,
          edges: tv ? FakeViewPadding.zero : null,
          tv: tv,
          replies: {'*': hold},
          (tour) async {
            await tour.openBook();
            final page = tester.state(_reading);
            tester.widget<PageBody>(find.byType(PageBody)).reader.changed =
                true;
            final close = (page as dynamic).close as Future<void> Function();
            final over = tester.element(_reading);
            unawaited(
              finishBook(over, tour.room, tour.book).then((_) => close()),
            );
            await tour.settle(40);
            final recording = await tour.playOver();
            await tour.shrinkRecording();
            expect(find.byType(FinishedBook), findsOneWidget);
            expect(recording.playing, isTrue);
            await tour.leaveTop(find.byType(FinishedBook));
            expect(held, isNotEmpty);
            if (!tv) expect(_reading, findsOneWidget);
            slow.complete();
            await tour.settle(40);
            expect(_reading, findsNothing);
            expect(recording.playing, isTrue);
            expect(tour.room.heard.value, recording);
            recording.pause();
          },
        );
      },
    );
  }
}

class _Over extends StatelessWidget {
  const _Over();
  @override
  Widget build(BuildContext context) => const Scaffold();
}
