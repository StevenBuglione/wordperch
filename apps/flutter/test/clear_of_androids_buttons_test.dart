import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/watching.dart';
import 'package:wordperch_playground/reader/live/orb.dart';
import 'package:wordperch_playground/reader/shelf_player.dart';
import 'package:wordperch_playground/reader/voice/scope.dart';
import 'package:wordperch_playground/reader/watch/run_strip.dart';
import 'package:wordperch_playground/studio/chat_preview/live.dart';
import 'package:wordperch_playground/ui/glass_notice.dart';

import 'support/film_scene.dart';
import 'support/phone_tour.dart';
import 'support/strip_clear.dart';

final _scenes = <String, Future<void> Function(PhoneTour tour)>{
  'The three ways of reading': (tour) async {
    await tour.visit(['reader', 'test']);
    await tour.tap('Reading mode');
    _shown(find.text('Focus'));
  },
  'More on a page': (tour) async {
    await tour.visit(['reader', 'test']);
    await tour.tap('More');
    _shown(find.text('Contents'));
  },
  'Find in a book': (tour) async {
    await tour.visit(['reader', 'test']);
    await tour.steps(['More', 'Find in book']);
    _shown(find.byType(EditableText));
  },
  'The speed of Listen': (tour) async {
    await tour.visit(['reader', 'test']);
    await tour.steps(['Reading mode', 'Listen']);
    await tour.tapStarting('Playback speed');
    _shown(find.text('1.5×'));
  },
  'The speed of Focus': (tour) async {
    await tour.visit(['reader', 'test']);
    await tour.steps(['Reading mode', 'Focus']);
    await tour.tapStarting('Playback speed');
    _shown(find.text('Expert'));
  },
  'Picked words': (tour) async {
    await tour.visit(['reader', 'test']);
    await tour.settle(40);
    final screen = tour.tester.view.physicalSize;
    await tour.tester.longPressAt(Offset(screen.width * .3, screen.height / 2));
    await tour.settle(20);
    _shown(find.text('Highlight'));
  },
  'Ask beside a book': (tour) async {
    await tour.visit(['reader', 'test']);
    await tour.steps(['More', 'Ask']);
    await tour.settle(20);
    _shown(find.byType(EditableText));
  },
  'The mini player over a book': (tour) async {
    await tour.visit(['reader', 'test']);
    await tour.steps(['Reading mode', 'Listen', 'Close book']);
    await tour.visit(['book', 'test']);
    _shown(find.byWidgetPredicate((one) => one is ShelfPlayer));
  },
  'Undo on a page': (tour) async {
    await tour.visit(['reader', 'test']);
    _undo(tour);
    await tour.settle(20);
    _shown(find.text('Undo'));
  },
  'Undo on Home': (tour) async {
    _undo(tour);
    await tour.settle(20);
    _shown(find.text('Undo'));
  },
};

void _shown(Finder what) => expect(what.hitTestable(), findsWidgets);

void _undo(PhoneTour tour) => showGlassNotice(
  tour.context,
  'Page deleted',
  action: (label: 'Undo', tap: () {}),
);

Future<void> _clear(PhoneTour tour, Size screen) async =>
    expect(await StripClear(tour, StripClear.stripOf(screen)).check(), isEmpty);

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (window, screen) in const [
    ('upright', StripClear.upright),
    ('on its side', StripClear.sideways),
    ('on a tablet', StripClear.tablet),
    ('on an upright tablet', StripClear.tabletUpright),
  ]) {
    final edges = StripClear.edges(screen);
    for (final MapEntry(key: name, value: open) in _scenes.entries) {
      testWidgets('$name $window stays clear of Android’s buttons', (
        tester,
      ) async {
        await PhoneTour.run(tester, screen: screen, edges: edges, (tour) async {
          await open(tour);
          await _clear(tour, screen);
        });
      });
    }

    filmVisit(
      'A film $window stays clear of Android’s buttons',
      screen: screen,
      edges: edges,
      (scene) async {
        await scene.play('lamp');
        scene.player.becomes(
          FilmState.playing,
          at: const Duration(minutes: 70),
        );
        await scene.tour.settle(2);
        await _clear(scene.tour, screen);
        await scene.tour.tap('Minimize');
        _shown(find.byType(RunStrip));
        await _clear(scene.tour, screen);
      },
    );

    testWidgets('A call $window stays clear of Android’s buttons', (
      tester,
    ) async {
      await PhoneTour.run(
        tester,
        screen: screen,
        edges: edges,
        around: (app, library) {
          final talks = PreviewTalks(() => library.books)
            ..hold = PreviewHold.listening;
          return VoiceScope(
            talks.create,
            audio: () => PreviewSound(mouth: talks.mouth),
            child: app,
          );
        },
        (tour) async {
          await tour.visit(['chats']);
          if (find.bySemanticsLabel('Talk').hitTestable().evaluate().isEmpty) {
            await tour.tap('New chat');
          }
          await tour.settle(20);
          await tour.tap('Talk');
          await tour.settle(40);
          await _clear(tour, screen);
          await tour.visit(['reader', 'test']);
          await tour.settle(40);
          _shown(find.byType(LiveOrb));
          await _clear(tour, screen);
        },
      );
    });
  }

  for (final (screen, edges) in const [
    (StripClear.upright, FakeViewPadding(top: 24, bottom: 24)),
    (StripClear.sideways, FakeViewPadding(top: 24)),
  ]) {
    testWidgets('a button under Android’s own is told at $screen', (
      tester,
    ) async {
      await PhoneTour.run(tester, screen: screen, edges: edges, (tour) async {
        await tour.visit(['reader', 'test']);
        final strip = StripClear(tour, StripClear.stripOf(screen));
        expect(strip.fixed, isNotEmpty);
      });
    });
  }
}
