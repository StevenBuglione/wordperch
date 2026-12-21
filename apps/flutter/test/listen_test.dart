import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/narration.dart';
import 'package:wordperch_playground/domain/text_anchor.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/focus/remote.dart';
import 'package:wordperch_playground/reader/listen_controller.dart';
import 'package:wordperch_playground/reader/listen_passage.dart';
import 'package:wordperch_playground/reader/listening_timeline.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/speech/speaker.dart';
import 'package:wordperch_playground/ui/glass_menu.dart';

import 'library_test.dart' show click;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

class _Voice implements Speaker {
  final phrases = <String>[];
  final callbacks = <Boundary>[];
  Completer<bool>? pending;
  @override
  Future<bool> speak(
    String text,
    double rate,
    String? voice,
    Boundary onWord, {
    bool deviceOnly = false,
  }) {
    phrases.add(text);
    callbacks.add(onWord);
    pending = Completer<bool>();
    return pending!.future;
  }

  @override
  Future<List<SpeechVoice>> voices() async => [];
  @override
  void stop() {
    if (pending?.isCompleted == false) pending!.complete(false);
  }

  @override
  void dispose() => stop();
}

void main() {
  test('sentences keep punctuation and never divide a surrogate pair', () {
    final input = '  “Check!”   Is it on?\n${'w' * 599}📚${'x' * 50}';
    final ranges = utterances(input);
    expect(ranges.map((p) => input.substring(p.start, p.end)).take(2), [
      '“Check!”',
      'Is it on?',
    ]);
    expect(ranges.length, 4);
    for (final r in ranges) {
      expect(validOffsets(input, r.start, r.end), isTrue);
      expect(r.end - r.start, lessThanOrEqualTo(600));
    }
    expect(utterances(' \n '), isEmpty);
  });

  testWidgets('pause, resume, old word event and timer leave an exact place', (
    t,
  ) async {
    final source = await ReadingSession.open(fixture(), 'u', 'test', null);
    final voice = _Voice();
    final player = ListenController(source, engine: voice);
    expect(voice.phrases, isEmpty);
    expect(source.changed, isFalse);
    player.toggle();
    voice.callbacks.first(2, 6);
    expect(source.offset, 2);
    player.pause();
    voice.callbacks.first(25, 27);
    expect(source.offset, 2);
    player.toggle();
    expect(voice.phrases.last, startsWith('book'));
    voice.callbacks.last(-2, 3);
    expect(source.offset, 2);
    player.skip(1);
    expect(source.offset, 31);
    expect(voice.phrases.length, 3);
    player.setTimer(15);
    await t.pump(const Duration(minutes: 15));
    expect(player.playing, isFalse);
    expect(player.sleep, 0);
    player.dispose();
    voice.callbacks.last(4, 8);
    expect(source.offset, 31);
    source.dispose();
    await t.pump();
  });
  testWidgets(
    'Scrubbing previews time, cancels cleanly and restarts speech only on release',
    (t) async {
      final source = await ReadingSession.open(fixture(), 'u', 'test', null);
      final voice = _Voice();
      final player = ListenController(source, engine: voice);
      await t.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: Center(
              child: SizedBox(
                width: 342,
                child: ListeningTimeline(player, portrait: true, height: 44),
              ),
            ),
          ),
        ),
      );
      player.toggle();
      await t.pump();
      final slider = find.byType(Slider);
      expect(t.getSize(slider).height, 44);
      final origin = t.getCenter(slider);
      final finger = await t.startGesture(origin);
      await finger.moveBy(const Offset(40, 0));
      await finger.moveBy(const Offset(60, 0));
      await t.pump();
      expect(t.widget<Slider>(slider).value, greaterThan(.65));
      expect(player.position, 0);
      expect(voice.phrases, hasLength(1));
      await finger.cancel();
      await t.pumpAndSettle();
      expect(t.widget<Slider>(slider).value, 0);
      expect(player.position, 0);
      expect(voice.phrases, hasLength(1));
      await t.timedDragFrom(
        origin,
        const Offset(100, 0),
        const Duration(milliseconds: 500),
      );
      await t.pumpAndSettle();
      expect(voice.phrases, hasLength(2));
      expect(player.position, greaterThan(.6));
      player.pause();
      await t.tapAt(origin - const Offset(108, 0));
      await t.pumpAndSettle();
      expect(voice.phrases, hasLength(2));
      expect(player.position, lessThan(.35));
      expect(player.playing, isFalse);
      player.dispose();
      source.dispose();
      await t.pump();
    },
  );
  for (final density in [1.0, 2.0]) {
    testWidgets('TV Listen remote preview, idle, rate and return at $density', (
      t,
    ) async {
      const speech = MethodChannel('wordperch/speech');
      final messenger =
          TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
      final events = <String>[];
      messenger.setMockMethodCallHandler(speech, (call) async {
        events.add(call.method);
        return null;
      });
      addTearDown(() => messenger.setMockMethodCallHandler(speech, null));
      t.view.devicePixelRatio = density;
      t.view.physicalSize = const Size(1920, 1080);
      addTearDown(t.view.reset);
      await t.pumpWidget(ReaderApplication(fixture(tv: true)));
      await t.pumpAndSettle();
      const down = LogicalKeyboardKey.arrowDown,
          ok = LogicalKeyboardKey.select,
          right = LogicalKeyboardKey.arrowRight,
          left = LogicalKeyboardKey.arrowLeft;
      Future<void> press(LogicalKeyboardKey key) async {
        await t.sendKeyEvent(key);
        await t.pumpAndSettle();
      }

      Future<void> back() async {
        await t.binding.handlePopRoute();
        await t.pumpAndSettle();
      }

      Future<void> idle() async {
        await t.pump(const Duration(seconds: 5));
        await t.pumpAndSettle();
      }

      for (final key in [down, ok, down, left, left, ok]) {
        await press(key);
      }
      final p = t
          .widget<RemotePlayer>(find.byType(RemotePlayer))
          .listen!
          .player;
      ListenPassage passage() =>
          t.widget<ListenPassage>(find.byType(ListenPassage));
      bool hidden() =>
          t.widget<RemotePlayer>(find.byType(RemotePlayer)).listen!.hidden;
      String? focused() => FocusManager.instance.primaryFocus?.debugLabel;
      expect(events, isEmpty);
      expect(focused(), 'play');
      expect(passage().preview, isNull);
      final before = p.r.offset;
      await press(down);
      await press(right);
      expect(passage().preview, closeTo(p.seekStep + p.position, 1e-8));
      expect(p.r.offset, before);
      await back();
      expect(passage().preview, isNull);
      expect(focused(), 'play');
      expect(p.r.offset, before);
      await press(down);
      await press(right);
      final target = p.track.target(passage().preview!);
      await press(ok);
      expect(p.r.offset, target);
      expect(events, isEmpty);
      await press(ok);
      expect(events, ['speak']);
      await idle();
      expect(hidden(), isTrue);
      await press(right);
      expect(p.r.offset, greaterThan(target));
      expect(p.playing, isTrue);
      expect(hidden(), isTrue);
      await press(down);
      expect(hidden(), isFalse);
      expect(focused(), 'play');
      await press(down);
      await idle();
      expect(hidden(), isFalse);
      expect(focused(), 'track');
      await back();
      await press(ok);
      expect(p.playing, isFalse);
      await press(right);
      await press(right);
      await press(ok);
      expect(p.rate, 1.2);
      await press(right);
      await press(ok);
      expect(find.text('Sleep timer'), findsOneWidget);
      await press(ok);
      expect(button('Preview Device default'), findsOneWidget);
      await back();
      expect(button('Speed'), findsOneWidget);
      await press(down);
      await press(ok);
      expect(find.text('1.5×'), findsOneWidget);
      await back();
      await back();
      await press(right);
      await press(ok);
      expect(button('Theme, Night'), findsOneWidget);
      expect(find.text('Text size'), findsNothing);
      await back();
      await press(down);
      await press(down);
      expect(focused(), 'listen');
      await press(right);
      await press(ok);
      expect(find.text('Select for controls'), findsOneWidget);
      await t.pumpWidget(const SizedBox());
      await t.pumpAndSettle();
    });
  }
  testWidgets(
    'Portrait listening menus follow their controls and cancel in place',
    (t) async {
      const speech = MethodChannel('wordperch/speech');
      final messenger = t.binding.defaultBinaryMessenger;
      messenger.setMockMethodCallHandler(
        speech,
        (call) async => call.method == 'voices' ? <Object>[] : null,
      );
      addTearDown(() => messenger.setMockMethodCallHandler(speech, null));
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = const Size(402, 874);
      addTearDown(t.view.reset);
      await t.pumpWidget(ReaderApplication(fixture()));
      await t.pumpAndSettle();
      await click(t, 'Continue reading');
      await click(t, 'Reading mode');
      await t.tap(find.text('Listen'));
      await t.pumpAndSettle();
      final menu = find.byType(GlassMenuReveal);
      final more = t.getRect(button('More'));
      final play = t.getCenter(button('Play'));
      await click(t, 'More');
      expect(t.getRect(menu).bottomRight, more.topRight - const Offset(0, 8));
      expect(t.getRect(menu).contains(play), isFalse);
      await t.tapAt(play);
      await t.pumpAndSettle();
      expect(menu, findsNothing);
      expect(button('Play'), findsOneWidget);
      await click(t, 'More');
      await click(t, 'Voice');
      expect(t.getRect(menu).bottomRight, more.topRight - const Offset(0, 8));
      expect(button('Preview Device default').hitTestable(), findsOneWidget);
      expect(
        t.getSize(button('Preview Device default')).shortestSide,
        greaterThanOrEqualTo(44),
      );
      await click(t, 'Back');
      expect(button('Voice').hitTestable(), findsOneWidget);
      await click(t, 'Sleep timer');
      expect(t.getRect(menu).bottomRight, more.topRight - const Offset(0, 8));
      await click(t, 'Back');
      expect(button('Reading mode'), findsOneWidget);
      await click(t, 'Sleep timer');
      await click(t, '15 minutes');
      await click(t, 'Sleep timer');
      expect(t.getCenter(menu).dx, closeTo(201, 4));
      await click(t, 'Off');
      expect(button('Sleep timer'), findsNothing);
      final speed = t.getRect(button('1.0×'));
      expect(speed.width, greaterThanOrEqualTo(44));
      await click(t, '1.0×');
      expect(t.getRect(menu).bottomLeft, speed.topLeft - const Offset(0, 8));
      expect(t.getCenter(button('0.8×')).dy, t.getCenter(button('1.8×')).dy);
      await t.drag(menu, const Offset(0, 95));
      await t.pumpAndSettle();
      expect(menu, findsNothing);
      expect(button('1.0×'), findsOneWidget);
      expect(t.getCenter(button('Play')), play);
      await t.pumpWidget(const SizedBox());
      await t.pumpAndSettle();
    },
  );
  testWidgets('Large type presents all five listening rates as a list', (
    t,
  ) async {
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = const Size(402, 874);
    t.view.padding = const FakeViewPadding(top: 54, bottom: 34);
    addTearDown(t.view.reset);
    await t.pumpWidget(ReaderApplication(fixture()));
    await t.pumpAndSettle();
    await click(t, 'Continue reading');
    await click(t, 'Reading mode');
    await t.tap(find.text('Listen'));
    await t.pumpAndSettle();
    t.platformDispatcher.textScaleFactorTestValue = 2;
    addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
    await t.pumpAndSettle();
    for (final name in ['Reading mode', '1.0×', 'Contents']) {
      expect(button(name).hitTestable(), findsOneWidget);
      expect(t.getBottomRight(button(name)).dy, lessThanOrEqualTo(840));
    }
    await click(t, '1.0×');
    expect(
      t.getCenter(button('0.8×')).dy,
      lessThan(t.getCenter(button('1.8×')).dy),
    );
    await click(t, '1.8×');
    expect(button('1.8×'), findsOneWidget);
    expect(button('Play'), findsOneWidget);
    await t.pumpWidget(const SizedBox());
    await t.pumpAndSettle();
  });
  for (final d in Display.values) {
    testWidgets('Listen stays paused on ${d.name} until Play', (t) async {
      const speech = MethodChannel('wordperch/speech');
      final events = <String>[];
      final messenger =
          TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
      messenger.setMockMethodCallHandler(speech, (call) async {
        events.add(call.method);
        if (call.method == 'voices') return <Object>[];
        return null;
      });
      addTearDown(() => messenger.setMockMethodCallHandler(speech, null));
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      await t.pumpWidget(ReaderApplication(fixture(tv: d.couch)));
      await t.pumpAndSettle();
      await click(t, 'Continue reading');
      if (d.couch) {
        await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
        await t.pumpAndSettle();
      }
      await click(t, 'Reading mode');
      await t.ensureVisible(find.text('Listen'));
      await t.tap(find.text('Listen'));
      await t.pumpAndSettle();
      expect(events, isEmpty);
      if (d.short) {
        expect(t.getCenter(button('Play')).dx, greaterThan(d.w / 2));
      } else {
        expect(t.getCenter(button('Play')).dx, closeTo(d.w / 2, 1));
      }
      await click(t, d.couch ? 'Ahead a sentence' : 'Next sentence');
      expect(events, isEmpty);
      await click(t, 'Play');
      expect(events, ['speak']);
      await click(t, 'Pause');
      expect(events, ['speak', 'stop']);
      final menu = find.byType(GlassMenuReveal);
      await click(t, 'More');
      expect(menu, findsOneWidget);
      final anchor = t.getRect(menu);
      await click(t, 'Voice');
      expect(button('Preview Device default').hitTestable(), findsOneWidget);
      expect(t.getRect(menu).right, closeTo(anchor.right, 1));
      await click(t, 'Back');
      await click(t, 'Sleep timer');
      expect(menu, findsOneWidget);
      expect(find.text('15 minutes').hitTestable(), findsOneWidget);
      await t.tap(find.text('15 minutes'));
      await t.pumpAndSettle();
      if (d.couch) {
        await click(t, 'More');
        await click(t, 'Speed');
      } else {
        await click(t, '1.0×');
      }
      await t.tap(find.text('1.5×'));
      await t.pumpAndSettle();
      expect(button('1.5×'), findsOneWidget);
      if (!d.couch && (!d.mobile || d.short)) await click(t, 'More');
      await click(t, 'Reading mode');
      await t.tap(find.text('Page'));
      await t.pumpAndSettle();
      expect(
        d.couch ? find.text('Select for controls') : button('Reading mode'),
        findsOneWidget,
      );
      await t.pumpWidget(const SizedBox());
      await t.pumpAndSettle();
      expect(t.takeException(), isNull);
    });
  }
}
