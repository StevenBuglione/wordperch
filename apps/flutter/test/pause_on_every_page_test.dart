import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/watching.dart';
import 'package:wordperch_playground/reader/composer/listening_capsule.dart';
import 'package:wordperch_playground/reader/composer/music_capsule.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/mini_player.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/watch/run_strip.dart';
import 'package:wordperch_playground/reader/workspace.dart';

import 'support/film_scene.dart';
import 'support/music.dart';
import 'support/phone_pages.dart';
import 'support/phone_tour.dart';
import 'support/recording.dart';

const _phone = Size(402, 874), _lying = Size(874, 402);
const _tablet = Size(834, 1194);

final _pause = find
    .bySemanticsLabel(RegExp(r'^Pause( reading aloud)?$'))
    .hitTestable();
final _play = find
    .bySemanticsLabel(RegExp(r'^(Play|Continue reading aloud)$'))
    .hitTestable();

Future<Recording> _hear(PhoneTour tour, {bool plays = true}) async {
  final tester = tour.tester;
  final session =
      (tester.state(find.byType(Workspace)) as dynamic).session
          as LibrarySession;
  final book =
      Recording(
          names: const ['Harbour', 'Open sea'],
          leftInBook: const Duration(hours: 2),
        )
        ..chapterHere = 1
        ..playing = true;
  session.playRecording!(book);
  await tour.settle(24);
  if (!plays) book.pause();
  await tester.binding.handlePopRoute();
  await tour.settle(24);
  return book;
}

void _visit(
  String name,
  Future<void> Function(PhoneTour tour) body, {
  Size screen = _phone,
  double textScale = 1,
}) {
  final page = phonePages.singleWhere((page) => page.name == name);
  testWidgets(
    '$name at $screen and $textScale',
    (tester) => PhoneTour.run(
      tester,
      screen: screen,
      textScale: textScale,
      state: page.state,
      path: page.path,
      layout: page.layout,
      replies: page.replies,
      music: page.sampleMusic,
      (tour) async {
        await body(tour);
      },
    ),
  );
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> pausesAndPlays(PhoneTour tour, Recording book) async {
    expect(_pause, findsOneWidget);
    await tour.tester.tap(_pause);
    await tour.settle(4);
    expect(book.playing, isFalse);
    await tour.tester.tap(_play);
    await tour.settle(4);
    expect(book.playing, isTrue);
  }

  for (final (name, screen, scale) in const [
    ('Library', _phone, 1.0),
    ('Library', _lying, 1.0),
    ('Search', _phone, 1.9),
    ('Highlights', _phone, 1.0),
    ('Settings', _phone, 1.0),
    ('Settings', _tablet, 1.0),
    ('A page', _phone, 1.0),
    ('A page, edited', _phone, 1.0),
    ('A note, edited', _phone, 1.9),
    ('Every cover', _phone, 1.0),
    ('Review cards', _lying, 1.0),
    ('Test me', _phone, 1.0),
  ]) {
    _visit(name, screen: screen, textScale: scale, (tour) async {
      final page = phonePages.singleWhere((page) => page.name == name);
      final book = await _hear(tour);
      await page.open(tour);
      await tour.settle();
      await pausesAndPlays(tour, book);
      if (find.byType(EditableText).hitTestable().evaluate().isEmpty) return;
      final keys = screen == _lying ? 200.0 : 336.0;
      tour.tester.view.viewInsets = FakeViewPadding(bottom: keys);
      await tour.settle();
      expect(
        tour.tester.getRect(_pause).bottom,
        lessThanOrEqualTo(screen.height - keys),
      );
      await pausesAndPlays(tour, book);
      tour.tester.view.viewInsets = FakeViewPadding.zero;
      await tour.settle();
      await pausesAndPlays(tour, book);
    });
  }

  _visit('A note, edited', screen: _lying, (tour) async {
    final page = phonePages.singleWhere(
      (page) => page.name == 'A note, edited',
    );
    final book = await _hear(tour);
    await page.open(tour);
    tour.tester.view.viewInsets = const FakeViewPadding(bottom: 200);
    await tour.settle();
    await pausesAndPlays(tour, book);
    final writing = tour.tester.getRect(find.byType(EditableText).last);
    final bar = tour.tester.getRect(find.byType(ListeningCapsule));
    expect(writing.right, lessThan(bar.left));
    expect(202 - writing.top, greaterThan(48));
  });

  _visit('A page, edited', screen: _tablet, (tour) async {
    final page = phonePages.singleWhere(
      (page) => page.name == 'A page, edited',
    );
    final book = await _hear(tour);
    await page.open(tour);
    tour.tester.view.viewInsets = const FakeViewPadding(bottom: 336);
    await tour.settle();
    await pausesAndPlays(tour, book);
    final bar = tour.tester.getRect(find.byType(MiniPlayer).hitTestable());
    final done = tour.tester.getRect(
      find.bySemanticsLabel('Done').hitTestable().last,
    );
    expect(done.bottom, lessThanOrEqualTo(bar.top));
  });

  _visit('Export', (tour) async {
    final page = phonePages.singleWhere((page) => page.name == 'Export');
    await _hear(tour);
    await page.open(tour);
    await tour.tester.drag(
      find.byType(CustomScrollView).hitTestable(),
      const Offset(0, -900),
    );
    await tour.settle();
    final bar = tour.tester.getRect(find.byType(MiniPlayer).hitTestable());
    final download = tour.tester.getRect(find.text('Download').hitTestable());
    expect(download.bottom, lessThan(bar.top));
  });

  _visit('Settings', textScale: 1.9, (tour) async {
    final page = phonePages.singleWhere((page) => page.name == 'Settings');
    final book = await _hear(tour);
    await page.open(tour);
    await tour.tester.tap(find.byType(MiniPlayer).hitTestable());
    await tour.settle(24);
    expect(find.byType(MiniPlayer).hitTestable(), findsNothing);
    expect(book.playing, isTrue);
    await tour.tester.binding.handlePopRoute();
    await tour.settle(24);
    await pausesAndPlays(tour, book);
  });

  testWidgets('a quiet audiobook adds no bar', (tester) {
    return PhoneTour.run(tester, screen: _phone, (tour) async {
      final book = await _hear(tour, plays: false);
      expect(_play, findsOneWidget);
      await tour.visit(['settings']);
      expect(_play, findsNothing);
      expect(_pause, findsNothing);
      expect(book.playing, isFalse);
    });
  });

  filmVisit('a running film has its bar in Settings', screen: _phone, (
    scene,
  ) async {
    await scene.play('lamp');
    scene.player.becomes(FilmState.playing, at: const Duration(minutes: 70));
    await scene.tour.settle(2);
    await scene.tour.tap('Minimize');
    await scene.tour.visit(['settings']);
    expect(find.byType(RunStrip).hitTestable(), findsOneWidget);
    await scene.tester.tap(_pause);
    await scene.tour.settle(4);
    expect(scene.player.state, FilmState.paused);
    expect(scene.player.opened.length, 1);
    await scene.tester.tap(_play);
    await scene.tour.settle(4);
    expect(scene.player.state, FilmState.playing);
    await scene.tester.binding.handlePopRoute();
    await scene.tour.settle();
    expect(find.byType(RunStrip).hitTestable(), findsOneWidget);
  });

  testWidgets('music goes on under a page opened from the book', (
    tester,
  ) async {
    final outputs = <FakeOutput>[];
    bool heard() => outputs.any((output) => output.playing && output.level > 0);
    await PhoneTour.run(tester, screen: _phone, music: RecordedMusic(), (
      tour,
    ) async {
      tour.session.music.makeOutput = () {
        final output = FakeOutput();
        outputs.add(output);
        return output;
      };
      final book = await tour.session.catalog.book('test');
      await tour.show(ReadingPage(tour.session, book, null));
      await tour.settle(60);
      expect(heard(), isTrue);
      expect(find.byType(MusicCapsule), findsNothing);
      await tour.show(const Scaffold(body: Text('Another page')));
      expect(find.byType(MusicCapsule).hitTestable(), findsOneWidget);
      await tour.tap('Pause music');
      expect(heard(), isFalse);
      await tour.tap('Play music');
      expect(heard(), isTrue);
    });
  });
}
