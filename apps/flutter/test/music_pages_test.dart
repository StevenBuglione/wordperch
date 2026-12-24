import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/music/card.dart';
import 'package:wordperch_playground/reader/music/chapters.dart';
import 'package:wordperch_playground/reader/music/dock.dart';
import 'package:wordperch_playground/reader/music/picker.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/studio/music/steps.dart';
import 'package:wordperch_playground/ui/press.dart';

import 'support/music.dart';
import 'support/phone_tour.dart';
import 'support/steady_binding.dart';

const phone = Size(402, 874), small = Size(375, 667), tablet = Size(834, 1194);
const whileReading = 'Music while you read';

void main() {
  SteadyTestBinding.ensureInitialized();
  setUpAll(PhoneTour.loadFonts);

  final outputs = <FakeOutput>[];
  late LibrarySession session;

  Future<void> run(
    WidgetTester t,
    Future<void> Function(PhoneTour tour) body, {
    RecordedMusic? music,
    Size screen = phone,
    double textScale = 1,
    String appearance = 'DARK',
    String language = 'en',
    String state = 'owner',
  }) {
    outputs.clear();
    t.platformDispatcher.localesTestValue = [Locale(language)];
    addTearDown(t.platformDispatcher.clearLocalesTestValue);
    return PhoneTour.run(
      t,
      (tour) async {
        session = tour.session;
        session.music.makeOutput = () {
          final output = FakeOutput();
          outputs.add(output);
          return output;
        };
        await body(tour);
      },
      music: music,
      state: state,
      screen: screen,
      textScale: textScale,
      appearance: appearance,
    );
  }

  Future<void> read(PhoneTour tour) async {
    tour.start(
      Navigator.of(tour.context).push<void>(
        MaterialPageRoute<void>(
          builder: (_) => ReadingPage(session, tour.book, null),
        ),
      ),
    );
    await tour.settle(40);
  }

  Finder pressed(String name) =>
      find.byWidgetPredicate((w) => w is Press && w.name == name);

  Future<void> press(PhoneTour tour, String name) async {
    await tour.tester.tap(pressed(name).hitTestable().first);
    await tour.settle(8);
  }

  Future<void> openPlayer(PhoneTour tour, [String name = 'Music']) async {
    await press(tour, name == 'Music' ? 'More' : 'Más');
    await press(tour, name);
  }

  Future<void> choose(PhoneTour tour) async {
    tour.start(openMusic(tour.context, session, session.music.choices('test')));
    await tour.settle(20);
  }

  testWidgets('A reader without access finds no music anywhere', (t) async {
    final music = RecordedMusic()
      ..instead = (path, _) =>
          path == 'me/music' ? http.Response('{"sources":[]}', 200) : null;
    await run(t, music: music, (tour) async {
      await tour.visit(['book', 'test']);
      await tour.tap('Details');
      expect(find.text(whileReading), findsNothing);
      await t.binding.handlePopRoute();
      await tour.settle();
      await read(tour);
      expect(find.byType(MusicButton), findsNothing);
      await press(tour, 'More');
      expect(find.text(whileReading), findsNothing);
      expect(outputs, isEmpty);
      expect(music.asked.toSet(), {'GET me/music'});
    });
  });

  testWidgets('An older server hides the owner’s page too', (t) async {
    final music = RecordedMusic(owner: true)
      ..instead = (path, _) => path.contains('music')
          ? http.Response('{"code":"not_found"}', 404)
          : null;
    await run(t, music: music, (tour) async {
      await tour.visit(['admin']);
      expect(tour.labels, isNot(contains('Music')));
      await tour.visit(['book', 'test']);
      await tour.tap('Details');
      expect(find.text(whileReading), findsNothing);
    });
  });

  testWidgets('A tablet keeps what it shows today', (t) async {
    final music = RecordedMusic();
    await run(t, music: music, screen: tablet, (tour) async {
      await read(tour);
      expect(find.byType(MusicButton), findsNothing);
      expect(music.asked, isEmpty);
      expect(outputs, isEmpty);
    });
  });

  testWidgets('A reader chooses an album for the book', (t) async {
    final music = RecordedMusic(step: 'choose');
    await run(t, music: music, (tour) async {
      await tour.visit(['book', 'test']);
      await tour.tap('Details');
      await tour.tap(whileReading);
      await tour.tap('Paper Lanterns');
      expect(outputs, isEmpty);
      await tour.tap('Use for this book');
      final change =
          jsonDecode(
                music.asked
                    .lastWhere((a) => a.startsWith('PUT'))
                    .split(' ')
                    .skip(2)
                    .join(' '),
              )
              as Map;
      expect(
        (change['on'], change['set'], change['item']),
        (true, 'music', 'a-1'),
      );
      expect(outputs, isEmpty);
      expect(find.textContaining('Paper Lanterns'), findsWidgets);
    });
  });

  testWidgets('A chapter gets other music, silence, or the book’s again', (
    t,
  ) async {
    final music = RecordedMusic();
    await run(t, music: music, (tour) async {
      await choose(tour);
      await tour.tap('Different music for some chapters');
      expect(find.byType(ChaptersPage), findsOne);
      Iterable<String> puts() => music.asked.where((a) => a.startsWith('PUT'));
      await tour.tap('The map room');
      await tour.tap('No music here');
      expect(puts().last, allOf(contains('"none"'), contains('["b"]')));
      await tour.tap('The last ferry');
      await tour.tap('Same as the book');
      expect(puts().last, allOf(contains('"nothing"'), contains('["c"]')));
      await tour.tap('Select');
      await tour.tap('High water');
      await tour.tap('The far bank');
      await tour.tap('Other music');
      await tour.tap('North Room');
      await tour.tapStarting('Use for');
      expect(puts().last, allOf(contains('a-2'), contains('["g","h"]')));
      expect(puts().last, isNot(contains('"on"')));
    });
  });

  testWidgets('Studio opens the chapters with three chosen', (t) async {
    await run(t, music: RecordedMusic(step: 'select'), (tour) async {
      await read(tour);
      final root = t.element(find.byType(WidgetsApp));
      Object? failed;
      var done = false;
      unawaited(
        showMusic(
          root,
          'music',
          'select',
        ).then((_) => done = true, onError: (Object error) => failed = error),
      );
      for (var i = 0; i < 120 && !done && failed == null; i++) {
        await tour.settle(1);
      }
      await tour.settle(6);
      expect(failed, isNull);
      expect(find.text('3 chosen'), findsOne);
    });
  });

  testWidgets('Circles take chapters by tapping and by dragging', (t) async {
    await run(t, music: RecordedMusic(), (tour) async {
      await choose(tour);
      await tour.tap('Different music for some chapters');
      await tour.tap('Select');
      Offset circle(String chapter) =>
          Offset(34, t.getCenter(find.text(chapter)).dy);
      await t.tapAt(circle('The map room'));
      await tour.settle(4);
      expect(find.text('1 chosen'), findsOne);
      await t.tapAt(circle('The map room'));
      await tour.settle(4);
      expect(find.text('Choose chapters'), findsOne);
      final finger = await t.startGesture(circle('The crossing'));
      for (final chapter in ['The map room', 'The last ferry']) {
        await finger.moveTo(circle(chapter));
        await tour.settle(1);
      }
      await finger.up();
      await tour.settle(4);
      expect(find.text('3 chosen'), findsOne);
    });
  });

  testWidgets('The reader’s menu opens the player', (t) async {
    await run(t, music: RecordedMusic(), (tour) async {
      await read(tour);
      expect(find.byType(MusicButton), findsNothing);
      expect(outputs.single.playing, isTrue);
      await openPlayer(tour);
      expect(find.byType(MusicCard), findsOne);
      expect(find.text('Low water'), findsOne);
      await press(tour, 'Pause music');
      expect(outputs.single.playing, isFalse);
      await press(tour, 'Next track');
      expect(find.text('Ropes'), findsOne);
      await tour.tap('Turn off music');
      expect(find.byType(MusicCard), findsNothing);
      expect(find.byType(MusicButton), findsNothing);
      expect(outputs.single.playing, isFalse);
      await t.tapAt(const Offset(200, 430));
      await tour.settle(8);
      await press(tour, 'More');
      expect(find.text(whileReading), findsOne);
    });
  });

  testWidgets('Only what the source offers is shown', (t) async {
    await run(t, music: RecordedMusic(step: 'bare'), (tour) async {
      await read(tour);
      await openPlayer(tour);
      expect(find.text('Kitchen tape 4'), findsOne);
      expect(pressed('Pause music'), findsOne);
      expect(pressed('Next track'), findsNothing);
      expect(find.text('Playing on'), findsNothing);
    });
  });

  testWidgets('A silent speaker says so and offers this phone', (t) async {
    final music = RecordedMusic(step: 'gone');
    await run(t, music: music, (tour) async {
      await read(tour);
      await openPlayer(tour);
      expect(
        find.text(
          'The Kitchen speaker isn’t answering, so the music has stopped.',
        ),
        findsOne,
      );
      expect(outputs, isEmpty);
      await tour.tap('Play here');
      expect(music.asked.last, isNot(contains('"play"')));
      expect(outputs.where((o) => o.playing), isNotEmpty);
      expect(music.commands, isEmpty);
    });
  });

  testWidgets('Choosing a speaker never starts it', (t) async {
    final music = RecordedMusic(step: 'places');
    await run(t, music: music, (tour) async {
      await read(tour);
      await openPlayer(tour);
      await tour.tapStarting('Kitchen');
      await tour.tap('Study');
      expect(music.asked, contains(contains('"destination":"study"')));
      expect(music.commands.where((c) => c.contains('"play"')), isEmpty);
    });
  });

  testWidgets('An empty folder explains itself in one line', (t) async {
    for (final (step, words, button) in [
      (
        'emptyReader',
        'Ask the person who runs your server to add some.',
        findsNothing,
      ),
      (
        'emptyOwner',
        'Choose the folders on your server that hold your music.',
        findsOne,
      ),
    ]) {
      await run(
        t,
        music: RecordedMusic(step: step, owner: step == 'emptyOwner'),
        state: step == 'emptyOwner' ? 'owner' : 'standard',
        (tour) async {
          await choose(tour);
          expect(find.text('No music yet'), findsOne);
          expect(find.text(words), findsOne);
          expect(find.text('Choose folders'), button);
        },
      );
    }
  });

  testWidgets('The owner adds a folder and says who may use it', (t) async {
    final music = RecordedMusic(owner: true);
    await run(t, music: music, (tour) async {
      await tour.visit(['admin', 'music']);
      expect(find.text('1,284 files'), findsOne);
      expect(find.text('Can’t find this folder'), findsOne);
      expect(find.text('You can always play it.'), findsOne);
      await tour.tap('Add a folder');
      expect(find.textContaining('Add Radio'), findsNothing);
      await tour.tap('Radio recordings');
      await tour.tap('Add Radio recordings');
      expect(
        music.asked,
        contains(
          'POST admin/plugins/wordperch-music-files/folders '
          '{"directory":"Radio recordings"}',
        ),
      );
      expect(find.text('Radio recordings'), findsOne);
      await tour.tap('Sam');
      final sent = music.asked.lastWhere((a) => a.startsWith('PUT'));
      expect(
        sent,
        startsWith('PUT admin/music/sources/wordperch-music-files/readers'),
      );
      expect(
        ((jsonDecode(sent.substring(sent.indexOf('{'))) as Map)['readers']
                as List)
            .toSet(),
        {'u', 'mae', 'jory', 'sam'},
      );
    });
  });

  testWidgets('The first folder lets the owner in', (t) async {
    final music = RecordedMusic(step: 'none', owner: true)
      ..instead = (path, request) =>
          path == 'admin/music' && request.method == 'GET'
          ? http.Response(
              jsonEncode({
                'sources': [
                  {
                    'id': 'wordperch-music-files',
                    'name': 'Music files',
                    'readers': <String>[],
                    'folders': {
                      'label': 'Music folders',
                      'reachable': true,
                      'folders': <Object>[],
                      'available': ['Albums'],
                    },
                  },
                ],
              }),
              200,
            )
          : null;
    await run(t, music: music, (tour) async {
      await tour.visit(['admin', 'music']);
      await tour.tap('Add a folder');
      await tour.tap('Albums');
      await tour.tap('Add Albums');
      expect(
        music.asked,
        contains(
          'PUT admin/music/sources/wordperch-music-files/readers '
          '{"readers":["u"]}',
        ),
      );
    });
  });

  testWidgets('Without a music plugin the owner is shown where to get one', (
    t,
  ) async {
    final music = RecordedMusic(step: 'noPlugin', owner: true);
    await run(t, music: music, (tour) async {
      await tour.visit(['admin', 'music']);
      expect(find.text('Add a folder'), findsNothing);
      expect(find.text('See plugins'), findsOne);
    });
  });

  testWidgets('Reduce Motion opens and changes the player at once', (t) async {
    t.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(t.platformDispatcher.clearAccessibilityFeaturesTestValue);
    await run(t, music: RecordedMusic(step: 'places'), (tour) async {
      await read(tour);
      await openPlayer(tour);
      final card = find.byType(MusicCard);
      final moving = find.ancestor(
        of: card,
        matching: find.byType(AnimatedSize),
      );
      final within = find.descendant(
        of: card,
        matching: find.byType(AnimatedSize),
      );
      final sized = [...moving.evaluate(), ...within.evaluate()];
      expect(sized, isNotEmpty);
      for (final found in sized) {
        expect((found.widget as AnimatedSize).duration, Duration.zero);
      }
    });
  });

  testWidgets('Every step has a name for a screen reader', (t) async {
    final semantics = t.ensureSemantics();
    await run(t, music: RecordedMusic(), (tour) async {
      await read(tour);
      await press(tour, 'More');
      expect(find.bySemanticsLabel('Music'), findsOne);
      await press(tour, 'Music');
      for (final name in ['Pause music', 'Next track', 'Turn off music']) {
        expect(find.bySemanticsLabel(name), findsOne);
      }
      expect(find.semantics.byValue(RegExp('^Music volume 50%')), findsOne);
    });
    semantics.dispose();
  });

  for (final language in ['en', 'es']) {
    for (final (screen, scale) in [(small, 1.0), (small, 2.0), (phone, 2.0)]) {
      testWidgets(
        'Everything fits at ${screen.width.round()} wide and ${scale}x in $language',
        (t) async {
          Future<void> at(
            RecordedMusic music,
            Future<void> Function(PhoneTour tour) body,
          ) => run(
            t,
            body,
            music: music,
            screen: screen,
            textScale: scale,
            language: language,
            appearance: scale == 1 ? 'PAPER' : 'DARK',
          );
          Future<void> card(PhoneTour tour) async {
            await read(tour);
            await openPlayer(tour, language == 'en' ? 'Music' : 'Música');
            expect(find.byType(MusicCard), findsOne);
            expect(
              t.getRect(find.byType(MusicCard)).top,
              greaterThanOrEqualTo(0),
            );
          }

          await at(RecordedMusic(), card);
          await at(RecordedMusic(step: 'places'), card);
          await at(RecordedMusic(step: 'gone'), card);
          await at(RecordedMusic(), (tour) async {
            await choose(tour);
            await tour.tap('Paper Lanterns');
          });
          await at(RecordedMusic(), (tour) async {
            await choose(tour);
            await tour.tap(
              language == 'en'
                  ? 'Different music for some chapters'
                  : tour.labels.firstWhere((l) => l.contains('capítulos')),
            );
            expect(find.byType(ChaptersPage), findsOne);
          });
          await at(RecordedMusic(owner: true), (tour) async {
            await tour.visit(['admin', 'music']);
            expect(find.text('Albums'), findsOne);
          });
        },
      );
    }
  }
}
