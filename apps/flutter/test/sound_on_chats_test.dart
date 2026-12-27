import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/composer/composer.dart';
import 'package:wordperch_playground/reader/composer/hub.dart';
import 'package:wordperch_playground/reader/composer/listening_capsule.dart';
import 'package:wordperch_playground/reader/composer/music_capsule.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/mini_player.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/workspace.dart';
import 'package:wordperch_playground/ui/navigation_mark.dart';

import 'support/music.dart';
import 'support/phone_tour.dart';
import 'support/recording.dart';

const _phone = Size(402, 874), _lying = Size(874, 402);
const _tablet = Size(834, 1194), _window = Size(1280, 800);
const _long =
    'The keeper wrote every ship down in a book that nobody has opened since '
    'the winter the lamp went out, and I would like to know what became of it, '
    'who took it away, whether the second key belongs to the same person, and '
    'why the daughter never asks her uncle about any of this until the ferry '
    'has gone and the two of them are alone on the island with the light.';

final _bar = find.byType(MiniPlayer).hitTestable();
final _capsule = find.byType(ListeningCapsule).hitTestable();
final _field = find.byType(Composer).hitTestable();

class _Scene {
  _Scene(this.tour, this.book, this.session);
  final PhoneTour tour;
  final Recording book;
  final LibrarySession session;
  WidgetTester get tester => tour.tester;

  Future<void> chats() async {
    await tour.tap('Chats');
    await tour.settle();
    if (_field.evaluate().isEmpty) {
      await tour.tap('New chat');
      await tour.settle();
    }
    expect(_field, findsOneWidget);
  }

  Future<void> list() async {
    await tour.tap('All chats');
    await tour.settle();
    expect(_field, findsNothing);
  }

  Future<void> keyboard(double height) async {
    tester.view.viewInsets = FakeViewPadding(bottom: height);
    await tour.settle();
  }

  Future<void> write(String words) async {
    await tester.enterText(
      find.descendant(of: _field, matching: find.byType(TextField)),
      words,
    );
    await tour.settle();
  }

  Future<void> tall() async {
    await write(_long);
    await write('$_long $_long $_long');
    await tour.tap('More room to write');
  }

  Future<void> stopsAndGoesOn(Finder place, String pause, String play) async {
    Finder named(String label) =>
        find.descendant(of: place, matching: find.bySemanticsLabel(label));
    expect(place, findsOneWidget);
    expect(book.playing, isTrue);
    await tester.tap(named(pause).first);
    await tour.settle(4);
    expect(book.playing, isFalse);
    expect(place, findsOneWidget);
    await tester.tap(named(play).first);
    await tour.settle(4);
    expect(book.playing, isTrue);
  }

  Future<void> header() async {
    expect(_bar, findsNothing);
    await stopsAndGoesOn(
      _capsule,
      'Pause reading aloud',
      'Continue reading aloud',
    );
  }

  Future<void> below() async {
    expect(_capsule, findsNothing);
    await stopsAndGoesOn(_bar, 'Pause', 'Play');
  }
}

void _visit(
  String name,
  Future<void> Function(_Scene scene) body, {
  required Size screen,
  double textScale = 1,
  bool plays = true,
}) => testWidgets(
  name,
  (tester) =>
      PhoneTour.run(tester, screen: screen, textScale: textScale, (tour) async {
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
        expect(_bar, findsOneWidget);
        expect(book.playing, plays);
        await body(_Scene(tour, book, session));
      }),
);

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (screen, scale) in const [
    (_phone, 1.0),
    (_phone, 1.9),
    (_tablet, 1.0),
    (_window, 1.0),
  ]) {
    _visit(
      'a tall field leaves the audiobook its button at $screen and $scale',
      screen: screen,
      textScale: scale,
      (scene) async {
        await scene.chats();
        await scene.header();
        await scene.keyboard(336);
        await scene.tall();
        await scene.header();
        await scene.keyboard(0);
        await scene.header();
      },
    );
  }

  for (final screen in const [_phone, _lying, _tablet]) {
    _visit('the list of chats has the audiobook at $screen', screen: screen, (
      scene,
    ) async {
      await scene.chats();
      await scene.list();
      await scene.below();
      await scene.keyboard(200);
      expect(find.byType(NavigationMark).hitTestable(), findsNothing);
      expect(
        scene.tester.getRect(_bar).bottom,
        lessThanOrEqualTo(screen.height - 200),
      );
      await scene.below();
    });
  }

  for (final screen in const [_phone, _lying, _tablet, _window]) {
    _visit('a chat on its own has the audiobook at $screen', screen: screen, (
      scene,
    ) async {
      await scene.tour.show(ChatRoute(scene.session, book: scene.tour.book));
      await scene.header();
      await scene.keyboard(200);
      await scene.write(_long);
      await scene.header();
      if (screen == _lying) return;
      await scene.tall();
      await scene.header();
    });
  }

  _visit('the capsule opens the audiobook from a chat', screen: _phone, (
    scene,
  ) async {
    await scene.tour.show(ChatRoute(scene.session, book: scene.tour.book));
    await scene.tester.tap(
      find
          .descendant(
            of: _capsule,
            matching: find.bySemanticsLabel(RegExp('^Back to the book')),
          )
          .first,
    );
    await scene.tour.settle(24);
    expect(_capsule, findsNothing);
    expect(scene.book.playing, isTrue);
    await scene.tester.binding.handlePopRoute();
    await scene.tour.settle(24);
    await scene.header();
  });

  for (final screen in const [_phone, _tablet]) {
    _visit(
      'a quiet audiobook leaves Chats as it was at $screen',
      screen: screen,
      plays: false,
      (scene) async {
        await scene.chats();
        await scene.keyboard(336);
        await scene.tall();
        expect(_capsule, findsNothing);
        await scene.tour.tap('Less room');
        await scene.keyboard(0);
        await scene.list();
        expect(_bar, screen == _phone ? findsOneWidget : findsNothing);
        await scene.keyboard(200);
        expect(_bar, findsNothing);
        await scene.keyboard(0);
        await scene.tour.show(ChatRoute(scene.session, book: scene.tour.book));
        expect(_capsule, findsNothing);
      },
    );
  }

  testWidgets('music under a page can be paused from its chat', (tester) async {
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
      await tour.tap('More');
      await tour.tap('Ask');
      final capsule = find.byType(MusicCapsule).hitTestable();
      expect(capsule, findsOneWidget);
      await tour.tap('Pause music');
      expect(heard(), isFalse);
      expect(capsule, findsOneWidget);
      await tour.tap('Play music');
      expect(heard(), isTrue);
    });
  });
}
