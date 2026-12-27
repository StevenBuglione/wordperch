import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart' show Json;
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/films.dart';
import 'package:wordperch_playground/data/watching.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/listening_dock.dart';
import 'package:wordperch_playground/reader/remote_screen.dart';
import 'package:wordperch_playground/reader/shelves.dart';
import 'package:wordperch_playground/reader/tv/pause/view.dart';
import 'package:wordperch_playground/reader/watch/open.dart';
import 'package:wordperch_playground/reader/watch/phone_rows.dart';
import 'package:wordperch_playground/reader/watch/picture.dart';
import 'package:wordperch_playground/reader/watch/seek_line.dart';
import 'package:wordperch_playground/speech/music_output.dart';
import 'package:wordperch_playground/speech/native_music.dart';
import 'package:wordperch_playground/studio/library.dart'
    show StudioLibrary, jsonReply;
import 'package:wordperch_playground/ui/couch/glass.dart';

import 'support/couch.dart';
import 'support/films.dart';
import 'support/phone_tour.dart';
import 'support/recording.dart';

const _phone = Size(402, 874), _sideways = Size(874, 402);
const _tv = Size(1920, 1080);

LibrarySession _session(WidgetTester tester) => tester
    .widget<DiscoveryView>(find.byType(DiscoveryView, skipOffstage: false))
    .session;

typedef Scene = ({
  PhoneTour tour,
  FilmServer server,
  PretendPlayer player,
  LibrarySession session,
});

void _visit(
  String name,
  Future<void> Function(Scene scene) body, {
  bool tv = false,
  Size? screen,
  double textScale = 1,
  String appearance = 'DARK',
  FilmServer Function()? made,
  PretendPlayer Function()? plays,
}) => testWidgets(name, (tester) async {
  final server = made?.call() ?? FilmServer();
  await PhoneTour.run(
    tester,
    (tour) async {
      final player = plays?.call() ?? PretendPlayer();
      final session = _session(tester);
      session.films.player = () => player;
      await tour.settle();
      await body((
        tour: tour,
        server: server,
        player: player,
        session: session,
      ));
    },
    screen: screen ?? (tv ? _tv : _phone),
    edges: tv ? FakeViewPadding.zero : null,
    tv: tv,
    textScale: textScale,
    appearance: appearance,
    replies: server.replies,
  );
});

extension on Scene {
  WidgetTester get tester => tour.tester;

  Future<void> press(LogicalKeyboardKey key, [int times = 1]) async {
    for (var i = 0; i < times; i++) {
      await tester.sendKeyEvent(key);
      await tour.settle(4);
    }
  }

  Future<void> hear() async {
    session.tvs.look();
    await tester.pump(const Duration(seconds: 16));
    await tour.settle();
  }

  Future<void> library() async {
    final couch = Couch(tester);
    await couch.back();
    await couch.along(LogicalKeyboardKey.arrowDown, 'Library');
    await couch.press(LogicalKeyboardKey.select);
    await tour.settle();
  }

  Future<void> play(
    String work, {
    bool trailer = false,
    BookAction? book,
  }) async {
    playFilm(
      tour.context,
      session,
      VideoCard.fromJson(server.card(work)),
      book ?? (_) {},
      trailer: trailer,
    ).ignore();
    await tour.settle();
  }

  Future<void> film(String work) async {
    openFilm(
      tour.context,
      session,
      VideoCard.fromJson(server.card(work)),
      (_) {},
    ).ignore();
    await tour.settle();
  }

  Future<void> scroll(double by) async {
    await tester.drag(
      find
          .byWidgetPredicate(
            (one) =>
                one is Scrollable && one.axisDirection == AxisDirection.down,
          )
          .hitTestable()
          .first,
      Offset(0, -by),
    );
    await tour.settle();
  }

  bool shows(String words) => find.textContaining(words).evaluate().isNotEmpty;
}

class _FilmsAndRecordings extends FilmServer {
  _FilmsAndRecordings({super.art});
  final books = StudioLibrary('owner').books;
  static const _heard = 5;

  @override
  http.Response? answer(http.BaseRequest request) {
    if (request.method != 'GET' || request.url.path != '/api/v2/books') {
      return super.answer(request);
    }
    final status = request.url.queryParameters['status'];
    final shown = switch (status) {
      null => books,
      'listening' => books.skip(2).take(_heard).toList(),
      _ => books.where((book) => book['status'] == status).toList(),
    };
    return jsonReply({
      'books': shown,
      'libraries': ['Stories'],
      'total': shown.length,
      'counts': {
        'all': books.length,
        for (final status in ['reading', 'unread', 'finished'])
          status: books.where((book) => book['status'] == status).length,
        'listening': _heard,
      },
    });
  }
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  group('the TV', () {
    _visit('keeps watching from Home', tv: true, (scene) async {
      expect(find.text('Continue Watching'), findsOneWidget);
      expect(scene.shows('48 min left'), isTrue);
    });

    _visit(
      'shows nothing of films where there are none',
      tv: true,
      made: () => FilmServer(films: false, series: false)..places.clear(),
      (scene) async {
        expect(find.text('Continue Watching'), findsNothing);
        await scene.library();
        expect(find.text('Recently Added'), findsWidgets);
        expect(find.text('To Watch'), findsNothing);
        expect(find.text('Films'), findsNothing);
      },
    );

    _visit('has films and series under To Watch', tv: true, (scene) async {
      await scene.library();
      expect(find.text('To Watch'), findsOneWidget);
      expect(find.text('TV Series'), findsOneWidget);
      await scene.tour.tap('Films');
      expect(find.bySemanticsLabel(RegExp('^Nine Doors')), findsOneWidget);
      expect(find.bySemanticsLabel(RegExp('^The Brass Hour')), findsNothing);
      await scene.tour.tap('TV Series');
      expect(find.bySemanticsLabel(RegExp('^The Brass Hour')), findsOneWidget);
    });

    _visit('starts an episode at the one to watch', tv: true, (scene) async {
      await scene.film('brass');
      await scene.press(LogicalKeyboardKey.arrowDown, 2);
      await scene.press(LogicalKeyboardKey.select);
      expect(scene.player.opened.single.path, endsWith('brass-3.mp4'));
    });

    _visit('pauses, steps ten seconds and goes on', tv: true, (scene) async {
      await scene.play('lamp');
      expect(scene.player.at, const Duration(minutes: 64));
      await scene.press(LogicalKeyboardKey.arrowRight);
      expect(scene.player.heard, ['seek ${64 * 60 + 10}']);
      await scene.press(LogicalKeyboardKey.select);
      expect(scene.player.state, FilmState.paused);
      expect(find.text('The Lamp Room'), findsOneWidget);
      await scene.press(LogicalKeyboardKey.arrowLeft, 2);
      expect(find.text('Play from here'), findsOneWidget);
      expect(find.text('1:03:50'), findsOneWidget);
      await scene.press(LogicalKeyboardKey.select);
      expect(scene.player.state, FilmState.playing);
      expect(scene.player.heard.last, 'seek ${64 * 60 - 10}');
      expect(scene.server.reports.last.$2['positionMs'], (64 * 60 - 10) * 1000);
    });

    _visit('keeps scenes ahead to a number and a time', tv: true, (
      scene,
    ) async {
      await scene.play('lamp');
      await scene.press(LogicalKeyboardKey.select);
      await scene.press(LogicalKeyboardKey.arrowDown);
      expect(scene.shows('finds the lamp still being lit'), isTrue);
      await scene.press(LogicalKeyboardKey.arrowRight);
      expect(find.text('Low Water'), findsOneWidget);
      expect(find.text('The Storm'), findsNothing);
      expect(find.text('What Ines Saw'), findsNothing);
      expect(find.text('1 h 8 min'), findsOneWidget);
    });

    _visit(
      'asks which subtitles',
      tv: true,
      plays: () => PretendPlayer(subtitles: [track('0', null, 'eng')]),
      (scene) async {
        await scene.play('lamp');
        await scene.press(LogicalKeyboardKey.select);
        await scene.press(LogicalKeyboardKey.arrowUp);
        await scene.press(LogicalKeyboardKey.select);
        await scene.press(LogicalKeyboardKey.arrowDown);
        await scene.press(LogicalKeyboardKey.select);
        expect(scene.player.subtitle, '0');
      },
    );

    _visit(
      'keeps the buttons after a long look at the subtitles',
      tv: true,
      plays: () => PretendPlayer(subtitles: [track('0', null, 'eng')]),
      (scene) async {
        await scene.play('lamp');
        await scene.press(LogicalKeyboardKey.select);
        await scene.press(LogicalKeyboardKey.arrowUp);
        await scene.press(LogicalKeyboardKey.select);
        await scene.tester.pump(const Duration(seconds: 15));
        await scene.press(LogicalKeyboardKey.select);
        await scene.tester.pump(const Duration(seconds: 7));
        await scene.tour.settle(2);
        expect(find.text('Scenes').hitTestable(), findsOneWidget);
      },
    );

    _visit('plays the film of its page with the Play key', tv: true, (
      scene,
    ) async {
      await scene.film('lamp');
      await scene.press(LogicalKeyboardKey.mediaPlayPause);
      expect(scene.player.opened.single.path, endsWith('lamp.mp4'));
      await scene.press(LogicalKeyboardKey.mediaPlayPause);
      expect(scene.player.state, FilmState.paused);
      expect(scene.player.opened, hasLength(1));
    });

    _visit('keeps the book’s colour out of a film', tv: true, (scene) async {
      bool flat() =>
          find.byType(CouchGlass).hitTestable().evaluate().every(FlatGlass.at);
      await scene.film('lamp');
      expect(find.byType(CouchGlass).hitTestable(), findsWidgets);
      expect(flat(), isTrue);
      await scene.play('lamp');
      await scene.press(LogicalKeyboardKey.select);
      expect(find.byType(CouchGlass).hitTestable(), findsWidgets);
      expect(flat(), isTrue);
    });

    _visit('goes to the next episode after ten seconds', tv: true, (
      scene,
    ) async {
      await scene.play('brass-1');
      scene.player.becomes(FilmState.ended);
      await scene.tour.settle(2);
      expect(scene.shows('Eleven Minutes'), isTrue);
      expect(scene.player.opened, hasLength(1));
      await scene.tester.pump(const Duration(seconds: 11));
      await scene.tour.settle();
      expect(scene.player.opened.last.path, endsWith('brass-2.mp4'));
    });

    _visit('says that a trailer is paused', tv: true, (scene) async {
      await scene.play('lamp', trailer: true);
      scene.player.becomes(FilmState.playing, at: const Duration(seconds: 5));
      await scene.tour.settle(4);
      expect(find.byType(PauseView), findsNothing);
      await scene.press(LogicalKeyboardKey.select);
      final view = find.byType(PauseView);
      Finder told(String words) =>
          find.descendant(of: view, matching: find.text(words));
      for (final words in ['Trailer', 'The Lamp Room', '0:05']) {
        expect(told(words), findsOneWidget, reason: words);
      }
      expect(told('Info'), findsNothing);
      await scene.press(LogicalKeyboardKey.arrowDown);
      await scene.press(LogicalKeyboardKey.select);
      expect(scene.player.state, FilmState.playing);
      expect(view, findsNothing);
      expect(scene.server.reports, isEmpty);
    });

    _visit('never offers the episode that just ended', tv: true, (scene) async {
      await scene.play('brass-3');
      Iterable<String> going() => scene.session.films.going.map((o) => o.work);
      expect(going(), contains('brass-3'));
      scene.player.becomes(FilmState.ended);
      scene.server.places.remove('brass-3');
      await scene.tour.settle(2);
      await scene.tester.pump(const Duration(seconds: 11));
      await scene.tour.settle();
      expect(scene.player.opened.last.path, endsWith('brass-4.mp4'));
      expect(going(), isNot(contains('brass-3')));
    });

    _visit('Back stops the next episode', tv: true, (scene) async {
      await scene.play('brass-1');
      scene.player.becomes(FilmState.ended);
      await scene.tour.settle(2);
      await scene.press(LogicalKeyboardKey.escape);
      await scene.tester.pump(const Duration(seconds: 20));
      expect(scene.player.opened, hasLength(1));
      expect(find.text('Play Now'), findsOneWidget);
    });

    _visit('never runs more than three episodes untouched', tv: true, (
      scene,
    ) async {
      await scene.play('brass-1');
      for (var i = 0; i < 3; i++) {
        scene.player.becomes(FilmState.ended);
        await scene.tester.pump();
        await scene.tester.pump(const Duration(seconds: 11));
        await scene.tour.settle();
      }
      expect(scene.player.opened, hasLength(4));
      scene.player.becomes(FilmState.ended);
      await scene.tester.pump(const Duration(seconds: 30));
      expect(scene.player.opened, hasLength(4));
      expect(find.text('Still watching?'), findsOneWidget);
      await scene.press(LogicalKeyboardKey.select);
      expect(scene.player.opened.last.path, endsWith('brass-5.mp4'));
    });

    _visit('goes on where it was when the server comes back', tv: true, (
      scene,
    ) async {
      await scene.play('lamp');
      scene.player.becomes(FilmState.playing, at: const Duration(minutes: 70));
      scene.server
        ..refuses = 'internal_error'
        ..refusesWith = 502;
      final said = scene.server.reports.length;
      scene.player.becomes(FilmState.failed, at: Duration.zero);
      await scene.tester.pump(const Duration(seconds: 4));
      expect(scene.player.opened, hasLength(1));
      expect(find.textContaining('can’t'), findsNothing);
      expect(
        scene.server.reports.skip(said).map((one) => one.$2['positionMs']),
        isNot(contains(0)),
      );
      scene.server.refuses = null;
      await scene.tester.pump(const Duration(seconds: 9));
      await scene.tour.settle();
      expect(scene.player.opened, hasLength(2));
      expect(scene.player.at, const Duration(minutes: 70));
      expect(scene.player.state, FilmState.playing);
    });

    _visit('keeps the place of a film whose file is gone', tv: true, (
      scene,
    ) async {
      await scene.play('lamp');
      scene.player.becomes(FilmState.playing, at: const Duration(minutes: 70));
      scene.server
        ..refuses = 'video_unreachable'
        ..refusesWith = 503;
      scene.player.becomes(FilmState.failed, at: Duration.zero);
      await scene.tester.pump(const Duration(seconds: 2));
      await scene.tester.pump(const Duration(seconds: 3));
      await scene.tester.pump(const Duration(seconds: 5));
      await scene.tour.settle();
      expect(find.text('The film can’t be reached right now.'), findsOneWidget);
      expect(
        scene.server.reports.map((one) => one.$2['positionMs']),
        isNot(contains(0)),
      );
      scene.server.refuses = null;
      await scene.press(LogicalKeyboardKey.select);
      expect(scene.player.at, const Duration(minutes: 70));
      expect(scene.player.state, FilmState.playing);
      scene.server.refuses = 'video_unreachable';
      scene.player.becomes(FilmState.failed, at: Duration.zero);
      for (var i = 0; i < 4; i++) {
        await scene.tester.pump(const Duration(seconds: 4));
      }
      await scene.tour.settle();
      await scene.press(LogicalKeyboardKey.escape);
      expect(find.text('Continue Watching'), findsOneWidget);
    });

    _visit('saves the very picture it stopped on', tv: true, (scene) async {
      await scene.play('lamp');
      await scene.press(LogicalKeyboardKey.select);
      const stopped = Duration(minutes: 64, milliseconds: 39);
      scene.player.becomes(FilmState.paused, at: stopped);
      await scene.tour.settle();
      expect(
        scene.server.reports.last.$2['positionMs'],
        stopped.inMilliseconds,
      );
      final said = scene.server.reports.length;
      scene.player.becomes(FilmState.paused);
      await scene.tour.settle();
      expect(scene.server.reports, hasLength(said));
    });

    _visit('saves the place after the server forgot the film', tv: true, (
      scene,
    ) async {
      await scene.play('lamp');
      scene.server.forgotten.add('play-lamp-0');
      scene.player.becomes(FilmState.playing, at: const Duration(minutes: 71));
      await scene.press(LogicalKeyboardKey.select);
      expect(scene.server.reports.last.$1, 'play-lamp-1');
      expect(scene.server.reports.last.$2['positionMs'], 71 * 60000);
      expect(scene.player.opened, hasLength(1));
      expect(scene.player.state, FilmState.paused);
    });

    _visit('waits for a film that is just being found again', tv: true, (
      scene,
    ) async {
      scene.server
        ..refuses = 'video_not_found'
        ..refusesWith = 404;
      await scene.play('lamp');
      expect(find.text('The film can’t be reached right now.'), findsOneWidget);
      await scene.press(LogicalKeyboardKey.select);
      expect(find.textContaining('can’t'), findsNothing);
      scene.server.refuses = null;
      await scene.tester.pump(const Duration(seconds: 3));
      await scene.tour.settle();
      expect(scene.player.at, const Duration(minutes: 64));
      expect(scene.player.state, FilmState.playing);
    });

    _visit('asks once more before it blames the TV', tv: true, (scene) async {
      await scene.play('lamp');
      scene.player.becomes(FilmState.failed);
      await scene.tester.pump(const Duration(seconds: 2));
      await scene.tour.settle();
      expect(scene.player.state, FilmState.playing);
    });

    _visit('stays paused through a break', tv: true, (scene) async {
      await scene.play('lamp');
      await scene.press(LogicalKeyboardKey.select);
      expect(scene.player.state, FilmState.paused);
      scene.player.becomes(FilmState.failed, at: Duration.zero);
      await scene.tester.pump(const Duration(seconds: 2));
      await scene.tour.settle();
      expect(scene.player.opened, hasLength(2));
      expect(scene.player.state, FilmState.paused);
      expect(scene.player.at, const Duration(minutes: 64));
    });

    _visit(
      'says so when the TV cannot play it',
      tv: true,
      made: () => FilmServer()
        ..refuses = 'video_cannot_play'
        ..mediaType = 'video/x-matroska'
        ..picture = 'hevc'
        ..sounds = const ['dts'],
      (scene) async {
        await scene.play('lamp');
        expect(find.text('This device can’t play this film.'), findsOneWidget);
        expect(
          find.text(
            'The file is MKV with HEVC video and DTS sound. '
            'Not every device plays that.',
          ),
          findsOneWidget,
        );
        await scene.press(LogicalKeyboardKey.escape);
        expect(find.text('Continue Watching'), findsOneWidget);
      },
    );
  });

  const silent = 'This device can’t play the sound of this film (DTS).';
  _visit(
    'the TV says once that it can’t play the sound',
    tv: true,
    made: () => FilmServer()..sounds = const ['dts'],
    plays: () => PretendPlayer()..silent = true,
    (scene) async {
      await scene.play('lamp');
      expect(find.text(silent), findsOneWidget);
      await scene.tester.pump(const Duration(seconds: 20));
      await scene.tour.settle(20);
      expect(find.text(silent), findsNothing);
      scene.player.becomes(FilmState.paused);
      await scene.tour.settle();
      scene.player.becomes(FilmState.playing);
      await scene.tour.settle();
      expect(find.text(silent), findsNothing);
    },
  );

  for (final large in [1.0, 2.0]) {
    _visit(
      'the phone says beside the name that it can’t play the sound at $large',
      textScale: large,
      made: () => FilmServer()..sounds = const ['dts'],
      plays: () => PretendPlayer()..silent = true,
      (scene) async {
        await scene.play('lamp');
        scene.player.becomes(FilmState.paused);
        await scene.tour.settle();
        final said = scene.tester.getRect(find.text(silent));
        expect(
          said.bottom,
          lessThan(scene.tester.getRect(find.byType(SeekLine)).top + 1),
        );
      },
    );
  }

  group('the phone', () {
    _visit(
      'shows the subtitles of a film above its buttons',
      plays: () => PretendPlayer(
        subtitles: [track('0', null, 'eng'), track('1', 'Para el mar', 'spa')],
      ),
      (scene) async {
        await scene.play('lamp');
        scene.player.becomes(FilmState.playing);
        await scene.tour.settle();
        await scene.tour.tap('Subtitles');
        expect(find.text('Off'), findsOneWidget);
        expect(find.text('English'), findsOneWidget);
        await scene.tour.tap('Spanish · Para el mar');
        expect(scene.player.subtitle, '1');

        const said = 'Quién encendió la lámpara?';
        scene.player.becomes(FilmState.paused, line: said);
        await scene.tour.settle();
        final line = scene.tester.getRect(find.text(said));
        final title = scene.tester.getRect(find.text('The Lamp Room').last);
        expect(line.bottom, lessThan(title.top));

        await scene.tour.tap('Subtitles');
        await scene.tour.tap('Off');
        expect(scene.player.subtitle, isNull);
      },
    );

    for (final aloud in [true, false]) {
      _visit('a tap ${aloud ? 'keeps' : 'hides'} the buttons, '
          '${aloud ? 'with' : 'without'} a screen reader', (scene) async {
        final device = scene.tester.platformDispatcher
          ..accessibilityFeaturesTestValue = FakeAccessibilityFeatures(
            accessibleNavigation: aloud,
          );
        addTearDown(device.clearAccessibilityFeaturesTestValue);
        await scene.play('lamp');
        scene.player.becomes(FilmState.paused);
        await scene.tour.settle();
        final close = find.bySemanticsLabel('Close').hitTestable();
        expect(close, findsOneWidget);
        await scene.tester.tapAt(const Offset(200, 260));
        await scene.tour.settle();
        expect(close, aloud ? findsOneWidget : findsNothing);
      });
    }

    _visit('a film started on the lock screen goes on when the phone wakes', (
      scene,
    ) async {
      final app = scene.tester.binding;
      await scene.play('lamp');
      for (final state in [
        AppLifecycleState.inactive,
        AppLifecycleState.hidden,
        AppLifecycleState.paused,
      ]) {
        app.handleAppLifecycleStateChanged(state);
      }
      expect(scene.player.state, FilmState.paused);
      await scene.player.play();
      for (final state in [
        AppLifecycleState.hidden,
        AppLifecycleState.inactive,
        AppLifecycleState.hidden,
        AppLifecycleState.paused,
      ]) {
        app.handleAppLifecycleStateChanged(state);
      }
      expect(scene.player.state, FilmState.playing);
      for (final state in [
        AppLifecycleState.hidden,
        AppLifecycleState.inactive,
        AppLifecycleState.resumed,
      ]) {
        app.handleAppLifecycleStateChanged(state);
      }
      expect(scene.player.state, FilmState.playing);
      await scene.tour.settle();
    });

    _visit('offers no subtitles where the film has none', (scene) async {
      await scene.play('lamp');
      expect(find.bySemanticsLabel('Pause'), findsOneWidget);
      expect(find.bySemanticsLabel('Subtitles'), findsNothing);
    });

    _visit('keeps watching from Home', (scene) async {
      await scene.tour.tapStarting('The Lamp Room, ');
      expect(scene.player.opened.single.path, endsWith('lamp.mp4'));
      expect(scene.player.at, const Duration(minutes: 64));
    });

    _visit('has one row in the Library', (scene) async {
      await scene.tour.tap('Library');
      await scene.tour.tap('Films & Series');
      expect(find.bySemanticsLabel(RegExp('^Nine Doors')), findsOneWidget);
    });

    _visit(
      'shows nothing of films where there are none',
      made: () => FilmServer(films: false, series: false)..places.clear(),
      (scene) async {
        expect(find.text('Continue Watching'), findsNothing);
        await scene.tour.tap('Library');
        expect(find.text('Films & Series'), findsNothing);
      },
    );

    _visit(
      'has a row of its own in the Library held sideways',
      screen: _sideways,
      (scene) async {
        expect(find.text('Continue Watching'), findsOneWidget);
        await scene.tour.tap('Library');
        await scene.scroll(520);
        final row = scene.tester.getRect(find.byType(PhoneFilms));
        final below = scene.tester.getRect(find.text('Authors'));
        expect(below.top, greaterThan(row.bottom));
        await scene.tour.tap('Films & Series');
        expect(find.bySemanticsLabel(RegExp('^Nine Doors')), findsOneWidget);
      },
    );

    _visit(
      'have their pill after Listening on a wide Library',
      screen: const Size(1440, 900),
      made: _FilmsAndRecordings.new,
      (scene) async {
        await scene.tour.visit(['library']);
        await scene.tour.settle(20);
        final pills = scene.tester
            .widgetList<Text>(
              find.descendant(
                of: find.byKey(const ValueKey('library pills')),
                matching: find.byType(Text),
              ),
            )
            .map((one) => one.data)
            .toList();
        final listening = pills.indexOf('Listening');
        expect(listening, greaterThan(0));
        expect(pills[listening + 1], '5');
        expect(pills[listening + 2], 'Films & Series');
      },
    );

    _visit(
      'fills the width with its picture held sideways',
      screen: _sideways,
      (scene) async {
        await scene.film('lamp');
        final picture = scene.tester.getRect(find.byType(FilmPicture).first);
        expect((picture.left, picture.right), (0, _sideways.width));
        final play = scene.tester.getRect(
          find.bySemanticsLabel(RegExp('^Resume')),
        );
        expect(play.bottom, lessThan(_sideways.height));
      },
    );

    _visit(
      'shows nothing of films held sideways where there are none',
      screen: _sideways,
      made: () => FilmServer(films: false, series: false)..places.clear(),
      (scene) async {
        expect(find.text('Continue Watching'), findsNothing);
        await scene.tour.tap('Library');
        await scene.scroll(520);
        expect(find.text('Authors'), findsOneWidget);
        expect(find.text('Films & Series'), findsNothing);
      },
    );

    _visit('tells no story on the page of the book', (scene) async {
      await scene.tour.visit(['book', '1']);
      await scene.tour.tap('The Lamp Room, Film · 2019');
      expect(scene.shows('finds the lamp still being lit'), isTrue);
    });

    _visit('opens a series at the episode to watch', (scene) async {
      await scene.film('brass');
      await scene.tour.tapStarting('Resume S1, E3');
      expect(scene.player.opened.single.path, endsWith('brass-3.mp4'));
    });

    _visit('marks a film as watched and keeps it off the TV', (scene) async {
      await scene.film('lamp');
      await scene.tour.tap('More');
      await scene.tour.tap('Don’t Show on the TV');
      expect(scene.server.offTv, isTrue);
      await scene.tour.tap('More');
      expect(find.text('Show on the TV Again'), findsOneWidget);
      await scene.tour.tap('Mark as Watched');
      expect(scene.server.places['lamp']!['watched'], isTrue);
    });
  });

  for (final tv in [false, true]) {
    final where = tv ? 'the TV' : 'the phone';
    _visit('a film and an audiobook never sound together on $where', tv: tv, (
      scene,
    ) async {
      final dock = ListeningDock(), recording = Recording();
      final sounding = scene.session.sounding
        ..leave()
        ..follow(dock, ValueNotifier(false));
      dock.park((
        book: CatalogBook.fromJson({
          'id': '9',
          'title': 'Aloud',
          'library': 'Stories',
        }),
        player: recording,
      ));
      recording.toggle();
      expect(sounding.on, isTrue);

      await scene.play('lamp');
      expect(sounding.on, isFalse);
      expect(scene.player.state, FilmState.playing);

      recording.toggle();
      await scene.tour.settle();
      expect(sounding.on, isTrue);
      expect(scene.player.state, FilmState.paused);
      recording.pause();
      dock.take();
    });

    _visit('the buttons outside the app play the film on $where', tv: tv, (
      scene,
    ) async {
      final messenger = scene.tester.binding.defaultBinaryMessenger;
      final sent = <MethodCall>[];
      messenger.setMockMethodCallHandler(NativeMusic.channel, (call) async {
        sent.add(call);
        return null;
      });
      Future<void> press(
        String name, [
        Map<String, Object?> values = const {},
      ]) async {
        await messenger.handlePlatformMessage(
          NativeMusic.channel.name,
          NativeMusic.channel.codec.encodeMethodCall(MethodCall(name, values)),
          (_) {},
        );
        await scene.tour.settle();
      }

      Map<Object?, Object?> shown() =>
          sent.lastWhere((call) => call.method == 'show').arguments as Map;

      final book = NativeMusic(), pressed = <MusicSignal>[];
      book.onSignal = pressed.add;
      await scene.play('brass-3');
      expect(
        (shown()['title'], shown()['artist']),
        ('Borrowed Time', 'The Brass Hour'),
      );
      expect((shown()['playing'], shown()['film']), (true, true));
      expect(shown()['backLabel'], 'Back 10 seconds');

      await press('pause');
      expect(scene.player.state, FilmState.paused);
      expect(shown()['playing'], isFalse);
      await press('toggle');
      expect(scene.player.state, FilmState.playing);
      final at = scene.player.at;
      await press('ahead');
      expect(scene.player.at, at + Watching.stride);
      await press('back');
      expect(scene.player.at, at);
      await press('seek', {'seek': 600.0});
      expect(scene.player.at, const Duration(minutes: 10));
      expect(pressed, isEmpty);

      Navigator.of(scene.tour.context, rootNavigator: true).pop();
      await scene.tour.settle();
      expect(sent.last.method, 'dispose');
      await press('play');
      expect(pressed, [MusicSignal.play]);
      book.dispose();
      messenger.setMockMethodCallHandler(NativeMusic.channel, null);
    });
  }

  _visit(
    'a film’s page names its book when the book is away',
    made: () => FilmServer()..bookAway = true,
    (scene) async {
      await scene.film('lamp');
      await scene.scroll(400);
      expect(find.text('Based on This Book'), findsOneWidget);
      expect(find.text('Ines Calloway'), findsOneWidget);
    },
  );

  _visit('the pause view opens the film’s book', tv: true, (scene) async {
    final opened = <String>[];
    await scene.play('lamp', book: (book) => opened.add(book.id));
    await scene.press(LogicalKeyboardKey.select);
    await scene.press(LogicalKeyboardKey.arrowDown, 2);
    await scene.press(LogicalKeyboardKey.arrowRight);
    await scene.press(LogicalKeyboardKey.select);
    expect(opened, ['1']);
  });

  group('the phone and the TV', () {
    Json state(Scene scene) => scene.server.states.last;

    Future<void> ask(Scene scene, String action) async {
      scene.server.asks(action);
      await scene.tester.pump(const Duration(seconds: 3));
      await scene.tour.settle();
    }

    _visit('the TV says what it plays and does what the phone asks', tv: true, (
      scene,
    ) async {
      expect(state(scene)['mode'], 'home');
      expect(state(scene)['can'], contains('watch'));
      await ask(scene, 'watch:lamp');
      expect(scene.player.opened.single.path, endsWith('lamp.mp4'));
      final film = state(scene)['film'] as Json;
      expect(state(scene)['mode'], 'film');
      expect(state(scene)['playing'], isTrue);
      expect(film['title'], 'The Lamp Room');
      expect(film['positionMs'], 64 * 60000);
      expect(state(scene)['bookId'], isNull);
      await ask(scene, 'seek:1200');
      expect(scene.player.at, const Duration(minutes: 20));
      await ask(scene, 'back');
      expect(scene.player.at, const Duration(minutes: 19, seconds: 50));
      await ask(scene, 'settle');
      expect(scene.player.state, FilmState.paused);
      expect(state(scene)['saved'], isTrue);
      expect(state(scene)['playing'], isFalse);
      expect(find.text('The Lamp Room'), findsOneWidget);
      await ask(scene, 'play');
      expect(scene.player.state, FilmState.playing);
      await ask(scene, 'key:home');
      expect(state(scene)['mode'], 'home');
      expect(state(scene)['film'], isNull);
      expect(find.text('Continue Watching'), findsOneWidget);
    });

    _visit('the phone steers the film on the TV', (scene) async {
      scene.server.watches();
      await scene.hear();
      await scene.tour.tapStarting('Playing on Living Room TV. The Lamp Room');
      expect(find.textContaining(RegExp(r'^1:04:[0-5]\d$')), findsOneWidget);
      await scene.tester.pump(const Duration(seconds: 1));
      await scene.tour.tap('Forward 10 seconds');
      await scene.tour.tap('Pause');
      expect(scene.server.sent, ['forward', 'pause']);
      await scene.tour.tap('Subtitles');
      await scene.tour.tap('English');
      expect(scene.server.sent.last, 'subtitles:0');
    });

    _visit('Watch here goes on where the TV stopped', (scene) async {
      scene.server.watches();
      await scene.hear();
      await scene.tour.tap('Watch here');
      expect(scene.server.sent, ['settle']);
      expect(scene.player.opened.single.path, endsWith('lamp.mp4'));
      expect(scene.player.at, const Duration(minutes: 70));
    });

    _visit('a film moves from the phone to the TV', (scene) async {
      scene.server.shows({
        'mode': 'home',
        'can': ['open', 'watch'],
      });
      await scene.hear();
      await scene.play('lamp');
      scene.player.becomes(FilmState.playing, at: const Duration(minutes: 65));
      await scene.tour.tap('Play on Living Room TV');
      expect(scene.server.sent, ['watch:lamp']);
      expect(scene.player.state, FilmState.paused);
      expect(scene.server.reports, isNotEmpty);
      scene.server.watches();
      await scene.hear();
      expect(find.text('Watch here'), findsWidgets);
    });

    _visit('the page of a film offers the TV too', (scene) async {
      scene.server.shows({
        'mode': 'home',
        'can': ['open', 'watch'],
      });
      await scene.hear();
      await scene.film('brass');
      await scene.tour.tap('More');
      await scene.tour.tap('Play on Living Room TV');
      expect(scene.server.sent, ['watch:brass-3']);
    });

    _visit('a TV that cannot play films is not offered', (scene) async {
      scene.server.shows({
        'mode': 'home',
        'can': ['open'],
      });
      await scene.hear();
      await scene.film('lamp');
      await scene.tour.tap('More');
      expect(find.text('Play on Living Room TV'), findsNothing);
      expect(find.text('Mark as Watched'), findsOneWidget);
    });
  });

  final out = Platform.environment['WATCH_OUT'];
  final art = Platform.environment['WATCH_ART'];
  if (out == null) return;
  group('pictures', () {
    FilmServer drawn() => FilmServer(art: art);
    void shoot(
      String name,
      Future<void> Function(Scene scene) body, {
      bool tv = false,
      Size? screen,
      double textScale = 1,
      String appearance = 'DARK',
      FilmServer Function()? made,
    }) => _visit(
      name,
      tv: tv,
      screen: screen,
      textScale: textScale,
      appearance: appearance,
      made: made ?? drawn,
      plays: () => PretendPlayer(
        sounds: [track('0', null, 'eng'), track('1', null, 'spa')],
        subtitles: [track('0', null, 'eng')],
      )..sound = '0',
      (scene) async {
        await scene.tour.loadPictures();
        await body(scene);
        await scene.tour.loadPictures();
        await scene.tour.settle();
        await scene.tour.photograph('$out/$name.png');
        final still = scene.player.opened.lastOrNull?.pathSegments.last;
        if (still != null) File('$out/$name.film').writeAsStringSync(still);
      },
    );

    shoot('tv-home', tv: true, (scene) async {
      await scene.press(LogicalKeyboardKey.arrowDown, 2);
    });
    shoot('tv-library', tv: true, (scene) async {
      await scene.library();
      await scene.tour.tap('Films');
    });
    shoot('tv-film', tv: true, (scene) => scene.film('lamp'));
    shoot('tv-film-below', tv: true, (scene) async {
      await scene.film('lamp');
      await scene.press(LogicalKeyboardKey.arrowDown, 2);
    });
    shoot('tv-series', tv: true, (scene) => scene.film('brass'));
    shoot('tv-series-below', tv: true, (scene) async {
      await scene.film('brass');
      await scene.press(LogicalKeyboardKey.arrowDown, 2);
    });
    shoot('tv-play', tv: true, (scene) async {
      await scene.play('lamp');
      scene.player.becomes(FilmState.playing, line: 'Who lit the lamp?');
      await scene.press(LogicalKeyboardKey.arrowRight);
    });
    shoot('tv-pause', tv: true, (scene) async {
      await scene.play('lamp');
      await scene.press(LogicalKeyboardKey.select);
    });
    shoot('tv-pause-info', tv: true, (scene) async {
      await scene.play('lamp');
      await scene.press(LogicalKeyboardKey.select);
      await scene.press(LogicalKeyboardKey.arrowDown);
    });
    shoot('tv-pause-scenes', tv: true, (scene) async {
      await scene.play('lamp');
      await scene.press(LogicalKeyboardKey.select);
      await scene.press(LogicalKeyboardKey.arrowDown);
      await scene.press(LogicalKeyboardKey.arrowRight);
      await scene.press(LogicalKeyboardKey.arrowDown);
    });
    shoot('tv-next', tv: true, (scene) async {
      await scene.play('brass-1');
      scene.player.becomes(FilmState.ended);
    });
    shoot('tv-book', tv: true, (scene) async {
      await scene.press(LogicalKeyboardKey.arrowDown, 3);
      await scene.press(LogicalKeyboardKey.select);
      await scene.press(LogicalKeyboardKey.arrowDown, 2);
    });

    shoot('phone-home', (scene) async {
      await scene.scroll(520);
    });
    shoot('phone-library', (scene) async {
      await scene.tour.tap('Library');
      await scene.scroll(300);
    });
    shoot('phone-shelf', (scene) async {
      await scene.tour.tap('Library');
      await scene.tour.tap('Films & Series');
    });
    for (final look in ['DARK', 'PAPER']) {
      final said = look.toLowerCase();
      shoot(
        'phone-film-$said',
        appearance: look,
        (scene) => scene.film('lamp'),
      );
      shoot(
        'phone-series-$said',
        appearance: look,
        (scene) => scene.film('brass'),
      );
      shoot(
        'phone-series-large-$said',
        appearance: look,
        textScale: 2.2,
        (scene) => scene.film('brass'),
      );
    }
    shoot('phone-film-below', (scene) async {
      await scene.film('lamp');
      await scene.scroll(560);
    });
    for (final (name, screen) in const [
      ('phone-remote', _phone),
      ('phone-remote-wide', _sideways),
    ]) {
      shoot(name, screen: screen, (scene) async {
        scene.server.watches();
        await scene.hear();
        showRemote(scene.tour.context, scene.session, 'den', 'TV');
      });
    }
    shoot('phone-remote-menu', (scene) async {
      scene.server.watches();
      await scene.hear();
      showRemote(scene.tour.context, scene.session, 'den', 'TV');
      await scene.tour.settle();
      await scene.tour.tap('Subtitles');
    });
    shoot('phone-remote-large', textScale: 2.2, (scene) async {
      scene.server.watches(work: 'brass-3', minute: 19);
      await scene.hear();
      await scene.tour.tapStarting('Playing on Living Room TV. ');
    });
    shoot('phone-home-on-tv', (scene) async {
      scene.server.watches();
      await scene.hear();
      await scene.scroll(520);
    });
    shoot('phone-film-on-tv', (scene) async {
      scene.server.watches();
      await scene.hear();
      await scene.film('lamp');
    });
    shoot('phone-play', (scene) async {
      scene.server.shows({
        'mode': 'home',
        'can': ['open', 'watch'],
      });
      await scene.hear();
      await scene.play('lamp');
      scene.player.becomes(FilmState.paused);
    });
    shoot('phone-play-wide', screen: _sideways, (scene) async {
      await scene.play('lamp');
    });
    shoot('side-home', screen: _sideways, (scene) async {
      await scene.scroll(230);
    });
    shoot('side-library', screen: _sideways, (scene) async {
      await scene.tour.tap('Library');
      await scene.scroll(520);
    });
    shoot('side-shelf', screen: _sideways, (scene) async {
      await scene.tour.tap('Library');
      await scene.tour.tap('Films & Series');
    });
    for (final look in ['DARK', 'PAPER']) {
      final said = look.toLowerCase();
      for (final work in ['lamp', 'brass']) {
        shoot(
          'side-$work-$said',
          screen: _sideways,
          appearance: look,
          (scene) => scene.film(work),
        );
      }
    }
    shoot('side-lamp-large', screen: _sideways, textScale: 2.2, (scene) {
      return scene.film('lamp');
    });
    shoot('side-lamp-below', screen: _sideways, (scene) async {
      await scene.film('lamp');
      await scene.scroll(330);
    });
    shoot('side-book', screen: _sideways, (scene) async {
      await scene.tour.visit(['book', '1']);
      await scene.scroll(700);
    });
    FilmServer both() => _FilmsAndRecordings(art: art);
    for (final (way, screen, home, library) in [
      ('upright', _phone, 330.0, 250.0),
      ('sideways', _sideways, 200.0, 370.0),
    ]) {
      shoot('both-home-top-$way', made: both, screen: screen, (_) async {});
      shoot('both-home-$way', made: both, screen: screen, (scene) async {
        await scene.scroll(home);
      });
      shoot('both-library-top-$way', made: both, screen: screen, (scene) async {
        await scene.tour.tap('Library');
      });
      shoot('both-library-$way', made: both, screen: screen, (scene) async {
        await scene.tour.tap('Library');
        await scene.scroll(library);
      });
    }
    shoot('phone-next', (scene) async {
      await scene.play('brass-1');
      scene.player.becomes(FilmState.ended);
    });
    shoot('phone-book', (scene) async {
      await scene.tour.visit(['book', '1']);
      await scene.scroll(1500);
    });
    shoot('ipad-film', screen: const Size(1180, 820), (scene) async {
      await scene.film('brass');
    });
    shoot('ipad-home', screen: const Size(1180, 820), (scene) async {
      await scene.scroll(500);
    });
  });
}
