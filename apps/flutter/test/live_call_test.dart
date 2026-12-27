import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/voice_agents.dart';
import 'package:wordperch_playground/reader/composer/composer.dart';
import 'package:wordperch_playground/reader/live/orb.dart';
import 'package:wordperch_playground/reader/live/stage.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/voice/audio.dart';
import 'package:wordperch_playground/reader/voice/scope.dart';
import 'package:wordperch_playground/reader/voice/tones.dart';
import 'package:wordperch_playground/studio/chat_preview/live.dart';
import 'package:wordperch_playground/studio/library.dart';
import 'package:wordperch_playground/ui/growing_glass.dart';

import 'support/phone_tour.dart';

const phone = Size(402, 874);

const _unasked = {
  'agents': [
    {
      'id': 'home',
      'name': 'Home voice',
      'destination': 'voice.home.test',
      'answeredBy': 'Claude',
      'paidBy': 'NOBODY',
      'allowed': false,
      'typed': true,
      'interrupts': true,
      'actions': <String>[],
      'languages': <String>[],
      'voices': [
        {'id': 'alto', 'name': 'Alto'},
      ],
    },
  ],
  'chosen': 'home',
};

class Phone extends PreviewSound {
  Phone(this.answers, {super.mouth});
  final List<Microphone> answers;
  final sounds = <Object>[];

  @override
  Future<Microphone> hear(ValueChanged<Uint8List> chunk, {Lost? lost}) async {
    if (answers.isNotEmpty) {
      final answer = answers.removeAt(0);
      if (answer is! MicrophoneOpen) return answer;
    }
    return super.hear(chunk, lost: lost);
  }

  @override
  void chime(Uint8List pcm, {VoidCallback? over}) {
    sounds.add(pcm);
    super.chime(pcm, over: over);
  }

  @override
  Future<void> release([Uint8List? last]) {
    if (last != null) sounds.add(last);
    return super.release(last);
  }
}

class Line {
  final phones = <Phone>[];
  final agents = <VoiceAgentInfo>[];
  List<Microphone> answers = [];

  Widget around(Widget app, StudioLibrary library) {
    final talks = PreviewTalks(() => library.books)
      ..hold = PreviewHold.listening;
    return VoiceScope(
      (agent, deeds, audio) {
        agents.add(agent);
        return talks.create(agent, deeds, audio);
      },
      audio: () {
        phones.add(Phone(answers, mouth: talks.mouth));
        return phones.last;
      },
      child: app,
    );
  }

  List<Object> get sounds => [for (final phone in phones) ...phone.sounds];
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> photograph(PhoneTour tour, String name) async {
    final folder = Platform.environment['CALL_PICTURES'];
    if (folder == null) return;
    await tour.loadPictures();
    await tour.photograph('$folder/$name.png');
  }

  Future<void> call(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour, Line line) body, {
    List<Microphone> microphone = const [],
    String appearance = 'DARK',
    double textScale = 1,
  }) async {
    final line = Line()..answers = [...microphone];
    await PhoneTour.run(
      tester,
      screen: phone,
      appearance: appearance,
      textScale: textScale,
      around: line.around,
      (tour) async {
        await tour.steps(['Chats']);
        await tour.settle(10);
        await photograph(tour, 'call-0-composer');
        await tour.tap('Talk');
        await tour.settle(20);
        await body(tour, line);
      },
    );
  }

  Finder named(String label) =>
      find.descendant(of: find.byType(LiveStage), matching: find.text(label));

  Future<void> controls(PhoneTour tour) async {
    await tour.settle(40);
    if (named('End').hitTestable().evaluate().isNotEmpty) return;
    await tour.tester.tap(find.byType(LiveOrb).last);
    await tour.settle(8);
  }

  testWidgets('who answers is said before the first call starts', (
    tester,
  ) async {
    final line = Line();
    await PhoneTour.run(
      tester,
      screen: phone,
      around: line.around,
      replies: {'GET me/voice/agents': _unasked},
      (tour) async {
        await tour.steps(['Chats']);
        await tour.settle(10);
        await tour.tap('Talk');
        await tour.settle(40);
        expect(named('Start talking'), findsOneWidget);
        const words =
            'Questions about your books are answered by your Claude account.';
        expect(named(words).hitTestable(), findsOneWidget);
        expect(line.agents, isEmpty, reason: 'no call has started');
        await photograph(tour, 'call-who-answers');
      },
    );
  });

  testWidgets('a call about no book names none', (tester) async {
    await PhoneTour.run(
      tester,
      screen: phone,
      around: Line().around,
      replies: {'GET me/voice/agents': _unasked},
      (tour) async {
        await tour.steps(['Chats']);
        tester.widget<Composer>(find.byType(Composer)).desk.useBook(null);
        await tour.settle(10);
        await tour.tap('Talk');
        await tour.settle(40);
        await photograph(tour, 'call-terms-no-book');
        expect(
          named('End stops the call at any time.').hitTestable(),
          findsOneWidget,
        );
      },
    );
  });

  for (final (shape, screen) in const [
    ('phone', phone),
    ('tablet', Size(1024, 1366)),
    ('web', Size(1440, 900)),
  ]) {
    testWidgets('a call from a book says where the voice goes, $shape', (
      tester,
    ) async {
      final line = Line();
      await PhoneTour.run(
        tester,
        screen: screen,
        around: line.around,
        replies: {'GET me/voice/agents': _unasked},
        (tour) async {
          final book = await tour.session.catalog.book('test');
          await tour.show(ReadingPage(tour.session, book, null));
          await tour.settle(40);
          await tour.tap('More');
          await tour.tap('Talk');
          await tour.settle(40);
          await photograph(tour, 'call-terms-$shape');
          for (final words in [
            'Your voice and this passage go to voice.home.test',
            'This call is about ${book.title}. End stops it at any time.',
            'Questions about your books are answered by your Claude account.',
            'Start talking',
          ]) {
            expect(named(words).hitTestable(), findsOneWidget);
          }
          expect(line.agents, isEmpty, reason: 'nothing is sent before Start');
          await tour.tap('Start talking');
          await controls(tour);
          expect(line.agents, hasLength(1));
          await tour.tap('End');
          await tour.settle(40);
          expect(find.byType(LiveStage), findsNothing);
          expect(find.byType(ReadingPage), findsOneWidget);
          expect(line.agents, hasLength(1));
        },
      );
    });
  }

  testWidgets('a call is made ready whenever Talk comes up or is touched', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: phone, around: Line().around, (
      tour,
    ) async {
      int readied() => tour.library.talksReadied;
      await tour.settle(10);
      await tour.steps(['Chats']);
      await tour.settle(20);
      final shown = readied();
      expect(shown, greaterThan(0));
      await tour.steps(['Show tabs']);
      await tour.settle(20);
      expect(readied(), shown);
      await tour.steps(['Chats']);
      await tour.settle(20);
      expect(readied(), shown + 1);
      await tour.tap('Talk');
      await tour.settle(20);
      expect(readied(), shown + 2);
    });
  });

  testWidgets('the voice and its service can be changed during a call', (
    tester,
  ) async {
    await call(tester, (tour, line) async {
      expect(named('Mute'), findsOneWidget);
      expect(named('Marin · ChatGPT'), findsOneWidget);
      await photograph(tour, 'call-1-start');
      await controls(tour);
      await tour.tap('Voice');
      expect(named('Cedar'), findsOneWidget);
      expect(named('Home voice'), findsOneWidget);
      await photograph(tour, 'call-2-voices');
      await tour.tap('Home voice');
      await photograph(tour, 'call-3-other-service');
      await tour.tap('Back');
      await tour.settle(20);
      expect(line.agents.last.id, 'home');
      expect(named('Alto · Home voice'), findsOneWidget);
      await photograph(tour, 'call-4-changed');
      expect(line.sounds, isNot(contains(hangUpTone)));
      await controls(tour);
      await tour.tap('End');
      expect(line.sounds.last, hangUpTone);
    });
  });

  testWidgets('a microphone that fails can be opened again or changed', (
    tester,
  ) async {
    await call(
      tester,
      microphone: const [
        MicrophoneFailed('start:-10875'),
        MicrophoneFailed('silent'),
      ],
      (tour, line) async {
        expect(named('Try again'), findsOneWidget);
        expect(named('Voice'), findsOneWidget);
        expect(line.sounds, isEmpty);
        await photograph(tour, 'call-5-failed');
        await tour.tap('Try again');
        expect(named('Try again'), findsOneWidget);
        await tour.tap('Try again');
        expect(line.phones, hasLength(1), reason: 'the same call goes on');
        expect(line.sounds, [readyTone]);
        expect(named('Mute'), findsWidgets);
      },
    );
  });

  testWidgets('opening the controls keeps the buttons already made', (
    tester,
  ) async {
    await call(tester, (tour, line) async {
      await controls(tour);
      final orb = tester.state(find.byType(LiveOrb).last);
      final panel = tester.state(find.byType(GrowingGlass));
      await tester.tapAt(const Offset(200, 90));
      await tour.settle(10);
      expect(tester.state(find.byType(LiveOrb).last), same(orb));
      expect(tester.state(find.byType(GrowingGlass)), same(panel));
      await controls(tour);
      expect(tester.state(find.byType(LiveOrb).last), same(orb));
      expect(tester.state(find.byType(GrowingGlass)), same(panel));
    });
  });

  testWidgets('tapping the orb midway turns the controls around smoothly', (
    tester,
  ) async {
    await call(tester, (tour, line) async {
      Rect shape() => tester
          .widget<GrowingGlass>(find.byType(GrowingGlass))
          .shape(Size.zero)
          .outerRect;
      Future<void> tap() =>
          tester.tapAt(tester.getCenter(find.byType(LiveOrb).last));
      await controls(tour);
      await tester.tapAt(const Offset(200, 90));
      await tour.settle(10);
      await tap();
      const frame = Duration(milliseconds: 16);
      final heights = <double>[];
      for (var i = 0; i < 40; i++) {
        if (i == 14 || i == 20) await tap();
        await tester.pump(frame);
        if (shape().height > 0) heights.add(shape().height);
      }
      final steps = [
        for (var i = 1; i < heights.length; i++) heights[i] - heights[i - 1],
      ];
      for (var i = 1; i < steps.length; i++) {
        expect((steps[i] - steps[i - 1]).abs(), lessThan(7), reason: '$steps');
      }
    });
  });

  testWidgets('a muted call keeps Unmute in sight', (tester) async {
    await call(tester, (tour, line) async {
      await controls(tour);
      await tour.tap('Mute');
      await tour.settle(60);
      expect(named('Unmute').hitTestable(), findsOneWidget);
      await photograph(tour, 'call-6-muted');
      await tour.tap('Unmute');
      await tour.settle(60);
      expect(named('Mute').hitTestable(), findsOneWidget);
      await tour.tester.tapAt(const Offset(200, 90));
      await tour.settle(20);
      expect(named('Mute').hitTestable(), findsNothing);
    });
  });

  testWidgets('a call that ends never offers Unmute on its way out', (
    tester,
  ) async {
    await call(tester, (tour, line) async {
      await controls(tour);
      await tester.tap(named('End').hitTestable());
      for (var i = 0; i < 40; i++) {
        await tester.pump(const Duration(milliseconds: 40));
        expect(named('Unmute').hitTestable(), findsNothing);
      }
    });
  });

  for (final (size, look) in [(1.0, 'PAPER'), (1.9, 'DARK')]) {
    testWidgets('the call fits at text size $size in $look', (tester) async {
      await call(tester, appearance: look, textScale: size, (tour, _) async {
        expect(tester.takeException(), isNull);
        expect(named('Voice').hitTestable(), findsOneWidget);
        await photograph(tour, 'call-7-$look-$size');
      });
    });
  }
}
