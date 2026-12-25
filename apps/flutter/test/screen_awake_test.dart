import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/app_lock.dart';
import 'package:wordperch_playground/data/device_screen_native.dart';
import 'package:wordperch_playground/domain/screen_rest.dart';
import 'package:wordperch_playground/reader/awake.dart';
import 'package:wordperch_playground/reader/live/stage.dart';
import 'package:wordperch_playground/reader/live/talk.dart';
import 'package:wordperch_playground/reader/lock/gate.dart';
import 'package:wordperch_playground/reader/lock/lock_screen.dart';
import 'package:wordperch_playground/reader/lock/password_entry.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/reader/voice/scope.dart';
import 'package:wordperch_playground/studio/chat_preview/live.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';
import 'package:wordperch_playground/ui/adaptive.dart';

import 'support/lock.dart';
import 'support/phone_pages.dart';
import 'support/phone_tour.dart';
import 'support/screen.dart';

const phone = Size(402, 874);
const almost = Duration(minutes: 9, seconds: 50);
const moment = Duration(seconds: 20);
const evening = Duration(hours: 2);

class LongNovel extends SampleNovel {
  @override
  List<String> get titles => const ['The Crossing', 'Salt and Ink', 'Low Tide'];

  @override
  String text(String title) =>
      '$title\n\n${'The tide went out and she kept on reading. ' * 600}';
}

void send(WidgetTester tester, List<AppLifecycleState> states) =>
    states.forEach(tester.binding.handleAppLifecycleStateChanged);

const leaving = [
  AppLifecycleState.inactive,
  AppLifecycleState.hidden,
  AppLifecycleState.paused,
];
const returning = [
  AppLifecycleState.hidden,
  AppLifecycleState.inactive,
  AppLifecycleState.resumed,
];

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> reading(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour, TestScreen screen, ReadingSession r)
    body,
  ) async {
    final screen = TestScreen();
    await PhoneTour.run(
      tester,
      screen: phone,
      around: (app, _) => AwakeScope(screen: screen, child: app),
      (tour) async {
        expect(screen.on, isFalse, reason: 'Home leaves the screen alone');
        final book = await tour.session.catalog.book('test');
        await tour.show(ReadingPage(tour.session, book, null));
        await tour.settle(40);
        final r = tester.widget<PageBody>(find.byType(PageBody)).reader;
        expect(screen.on, isTrue);
        await body(tour, screen, r);
      },
    );
    expect(screen.on, isFalse);
  }

  test('the screen stays on only in front and only for a need', () {
    bool on(List<ScreenNeed> needs, {bool front = true, bool lately = true}) =>
        screenStaysOn(front: front, touchedLately: lately, needs: needs);
    expect(on([]), isFalse);
    expect(on([ScreenNeed.whileTouched]), isTrue);
    expect(on([ScreenNeed.whileTouched], lately: false), isFalse);
    expect(on([ScreenNeed.throughout], lately: false), isTrue);
    expect(on([ScreenNeed.throughout], front: false), isFalse);
    expect(
      on([ScreenNeed.whileTouched, ScreenNeed.throughout], lately: false),
      isTrue,
    );
  });

  testWidgets('a book page rests ten minutes after the last touch', (
    tester,
  ) async {
    await reading(tester, (tour, screen, r) async {
      await tester.tapAt(phone.center(Offset.zero));
      await tester.pump(almost);
      expect(screen.on, isTrue);
      await tester.tapAt(phone.center(Offset.zero));
      await tester.pump(almost);
      expect(screen.on, isTrue, reason: 'a touch starts the time again');
      await tester.pump(moment);
      expect(screen.on, isFalse);
      await tester.pump(evening);
      expect(screen.on, isFalse);
      await tester.tapAt(phone.center(Offset.zero));
      expect(screen.on, isTrue);
    });
  });

  testWidgets('a page turn without a touch starts the time again', (
    tester,
  ) async {
    await reading(tester, (tour, screen, r) async {
      await tester.pump(almost);
      r.seek(r.offset + 40);
      await tester.pump(almost);
      expect(screen.on, isTrue);
      await tester.pump(moment);
      expect(screen.on, isFalse);
    });
  });

  testWidgets('Focus keeps the screen on only while it plays', (tester) async {
    await reading(tester, (tour, screen, r) async {
      Future<void> play(Duration time) async {
        for (var gone = Duration.zero; gone < time; gone += moment) {
          if (!r.playing) {
            r
              ..seek(0)
              ..start();
          }
          await tester.pump(moment);
          expect(screen.on, isTrue);
        }
      }

      r.mode(true);
      await tour.settle();
      await tester.pump(readingRest);
      expect(screen.on, isFalse, reason: 'Focus opens paused');

      await play(readingRest * 2);
      r
        ..seek(0)
        ..start();
      await tester.pump(const Duration(seconds: 2));
      expect(r.playing, isTrue);
      r.pause();
      await tester.pump(almost);
      expect(screen.on, isTrue);
      await tester.tapAt(const Offset(4, 400));
      r.pause();
      await tester.pump(almost);
      expect(screen.on, isTrue, reason: 'a touch starts the time again');
      await tester.pump(moment);
      expect(screen.on, isFalse);
      await tester.pump(evening);
      expect(screen.on, isFalse);

      r.start();
      expect(screen.on, isTrue, reason: 'playing again');
      await play(readingRest * 2);
      r
        ..pause()
        ..mode(false);
      await tour.settle();
      await tester.pump(readingRest);
      expect(screen.on, isFalse);
    });
  });

  testWidgets('an hour of Focus without a touch never lets go of the screen', (
    tester,
  ) async {
    final screen = TestScreen();
    await PhoneTour.run(
      tester,
      screen: phone,
      novel: LongNovel(),
      settings: {'reader.focusWpm': '150'},
      around: (app, _) => AwakeScope(screen: screen, child: app),
      (tour) async {
        await tour.visit(['reader', 'test']);
        await tour.steps(['Reading mode', 'Focus']);
        final r = tour.focused;
        r.start();
        screen.told.clear();
        final began = r.section, counted = <int>{};
        for (var gone = Duration.zero; gone < const Duration(hours: 1);) {
          final step = Duration(seconds: r.playing ? 5 : 1);
          await tester.pump(step);
          gone += step;
          final going = r.playing || r.turns.moving;
          expect(going, isTrue, reason: 'stopped after $gone');
          if (r.turns.moving) counted.add(r.section);
        }
        expect(r.section, greaterThan(began));
        expect(counted, isNotEmpty, reason: 'a countdown was seen');
        expect(screen.on, isTrue);
        expect(screen.told, isEmpty);
        r.pause();
      },
    );
  });

  testWidgets('a chapter end waiting in Focus lets the screen rest', (
    tester,
  ) async {
    final screen = TestScreen();
    await PhoneTour.run(
      tester,
      screen: phone,
      around: (app, _) => AwakeScope(screen: screen, child: app),
      (tour) async {
        await finishFocusChapter(tour);
        final r = tour.focused;
        expect(r.turns.moving, isTrue);
        expect(screen.on, isTrue);
        await tester.tapAt(const Offset(200, 300));
        expect(r.turns.moving, isFalse);
        await tester.pump(almost);
        expect(r.turns.active && !r.playing, isTrue);
        expect(screen.on, isTrue);
        await tester.pump(moment);
        expect(screen.on, isFalse);
        r.toggle();
        await tour.settle(20);
        expect(r.playing, isTrue);
        expect(screen.on, isTrue, reason: 'the next chapter plays');
        r.pause();
      },
    );
  });

  testWidgets('Listen reading on by itself does not keep the screen on', (
    tester,
  ) async {
    await reading(tester, (tour, screen, r) async {
      r.listen();
      await tour.settle();
      await tester.pump(almost);
      unawaited(r.load(r.section, r.offset + 40));
      await tester.pump(moment);
      expect(screen.on, isFalse);
    });
  });

  testWidgets('leaving the book or covering it lets the screen rest', (
    tester,
  ) async {
    await reading(tester, (tour, screen, r) async {
      await tour.show(const Scaffold(body: Text('Another page')));
      expect(screen.on, isFalse);
      await tester.tapAt(phone.center(Offset.zero));
      expect(screen.on, isFalse);
      Navigator.pop(tester.element(find.text('Another page')));
      await tour.settle();
      expect(screen.on, isTrue);
      Navigator.pop(tester.element(find.byType(ReadingPage)));
      await tour.settle();
      expect(find.byType(ReadingPage), findsNothing);
      expect(screen.on, isFalse);
      await tester.tapAt(phone.center(Offset.zero));
      expect(screen.on, isFalse);
    });
  });

  testWidgets('the background always lets the screen rest', (tester) async {
    await reading(tester, (tour, screen, r) async {
      r.mode(true);
      await tour.settle();
      send(tester, [AppLifecycleState.inactive]);
      expect(screen.on, isFalse);
      send(tester, [AppLifecycleState.hidden, AppLifecycleState.paused]);
      await tester.pump(evening);
      expect(screen.on, isFalse);
      send(tester, returning);
      await tour.settle();
      expect(screen.on, isTrue);
    });
  });

  testWidgets('a call keeps the screen on only while it fills the screen', (
    tester,
  ) async {
    final screen = TestScreen();
    await PhoneTour.run(
      tester,
      screen: phone,
      around: (app, library) => AwakeScope(
        screen: screen,
        child: VoiceScope(
          (PreviewTalks(
            () => library.books,
          )..hold = PreviewHold.listening).create,
          child: app,
        ),
      ),
      (tour) async {
        await tour.steps(['Chats']);
        await tour.settle(10);
        expect(screen.on, isFalse);
        await tour.tap('Talk');
        await tour.settle(20);
        LiveTalk talk() =>
            tester.widget<LiveStage>(find.byType(LiveStage)).talk;
        expect(talk().active && talk().expanded, isTrue);
        expect(screen.on, isTrue);
        await tester.pump(readingRest + moment);
        expect(screen.on, isTrue);
        send(tester, leaving);
        expect(screen.on, isFalse);
        send(tester, returning);
        await tour.settle();
        expect(screen.on, isTrue);
        talk().minimise();
        await tour.settle();
        expect(screen.on, isFalse);
        talk().expand();
        await tour.settle();
        expect(screen.on, isTrue);
        unawaited(talk().end());
        await tour.settle(20);
        expect(screen.on, isFalse);
      },
    );
  });

  testWidgets('a call that is cut off lets the screen rest', (tester) async {
    final screen = TestScreen();
    await PhoneTour.run(
      tester,
      screen: phone,
      around: (app, library) => AwakeScope(
        screen: screen,
        child: VoiceScope(
          (PreviewTalks(() => library.books)..hold = PreviewHold.lost).create,
          child: app,
        ),
      ),
      (tour) async {
        await tour.steps(['Chats']);
        await tour.settle(10);
        await tour.tap('Talk');
        await tour.settle(40);
        final talk = tester.widget<LiveStage>(find.byType(LiveStage)).talk;
        expect(talk.on.value && talk.expanded, isTrue);
        expect(screen.on, isFalse);
        talk.gone();
        await tour.settle();
      },
    );
  });

  testWidgets('the app lock lets the screen rest over anything', (
    tester,
  ) async {
    final f = LockFixture();
    await f.locked(always: true);
    f.keeper = AppLockKeeper(f.vault, f.phone, f.biometrics);
    final screen = TestScreen();
    Future<void> password() async {
      tester
          .state<PasswordEntryState>(find.byType(PasswordEntry))
          .widget
          .entered('246810');
      await tester.pumpAndSettle();
    }

    await tester.pumpWidget(
      AwakeScope(
        screen: screen,
        child: AppLockGate(
          keeper: f.keeper,
          erase: () async {},
          app: (_) => MaterialApp(
            home: StaysAwake(
              watch: null,
              need: () => ScreenNeed.throughout,
              child: const Text('Chapter One'),
            ),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.byType(LockScreen), findsOneWidget);
    expect(screen.on, isFalse);
    await password();
    expect(screen.on, isTrue);
    send(tester, leaving);
    await tester.pumpAndSettle();
    send(tester, returning);
    await tester.pumpAndSettle();
    expect(find.byType(LockScreen), findsOneWidget);
    expect(screen.on, isFalse);
    await tester.tapAt(const Offset(200, 40));
    expect(screen.on, isFalse);
    await password();
    expect(screen.on, isTrue);
    await tester.pumpWidget(const SizedBox());
    expect(screen.on, isFalse);
  });

  testWidgets('starting again lets go of what a crash left on', (tester) async {
    final screen = TestScreen(on: true);
    await tester.pumpWidget(
      AwakeScope(screen: screen, child: const SizedBox()),
    );
    expect(screen.told, [false]);
    expect(screen.on, isFalse);
    await tester.pumpWidget(
      AwakeScope(
        screen: screen,
        child: MaterialApp(
          home: StaysAwake(
            watch: null,
            need: () => ScreenNeed.throughout,
            child: const SizedBox(),
          ),
        ),
      ),
    );
    expect(screen.on, isTrue);
    await tester.pumpWidget(
      AwakeScope(key: UniqueKey(), screen: screen, child: const SizedBox()),
    );
    expect(screen.on, isFalse);
  });

  testWidgets('a television rests ten minutes after the last key', (
    tester,
  ) async {
    final screen = TestScreen();
    final need = ValueNotifier(ScreenNeed.whileTouched);
    addTearDown(need.dispose);
    await tester.pumpWidget(
      AwakeScope(
        screen: screen,
        child: DisplayScope(
          true,
          child: MaterialApp(
            home: StaysAwake(
              watch: need,
              need: () => need.value,
              child: const Text('Chapter One'),
            ),
          ),
        ),
      ),
    );
    expect(screen.on, isTrue);
    await tester.pump(almost);
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await tester.pump(almost);
    expect(screen.on, isTrue);
    await tester.pump(moment);
    expect(screen.on, isFalse);
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    expect(screen.on, isTrue);
    need.value = ScreenNeed.throughout;
    await tester.pump(evening);
    expect(screen.on, isTrue);
    need.value = ScreenNeed.whileTouched;
    await tester.pump(almost + moment);
    expect(screen.on, isFalse);
  });

  testWidgets('the phone is told, and one that cannot listen is fine', (
    tester,
  ) async {
    final messages = tester.binding.defaultBinaryMessenger;
    final told = <MethodCall>[];
    const screen = PhoneScreen();
    messages.setMockMessageHandler(PhoneScreen.channel.name, (_) async => null);
    await screen.stayOn(on: true);
    messages.setMockMethodCallHandler(PhoneScreen.channel, (call) async {
      told.add(call);
      return null;
    });
    addTearDown(
      () => messages.setMockMethodCallHandler(PhoneScreen.channel, null),
    );
    await screen.stayOn(on: true);
    await screen.stayOn(on: false);
    expect(
      [for (final call in told) (call.method, call.arguments)],
      [('stayOn', true), ('stayOn', false)],
    );
  });
}
