import 'dart:async';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/narration.dart';
import 'package:wordperch_playground/domain/text_anchor.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/listen_controller.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/speech/speaker.dart';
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
      } else {
        await click(t, 'Reading mode');
      }
      await t.ensureVisible(find.text('Listen'));
      await t.tap(find.text('Listen'));
      await t.pumpAndSettle();
      expect(events, isEmpty);
      expect(t.getCenter(button('Play')).dx, closeTo(d.w / 2, 1));
      await click(t, 'Next sentence');
      expect(events, isEmpty);
      await click(t, 'Play');
      expect(events, ['speak']);
      await click(t, 'Pause');
      expect(events, ['speak', 'stop']);
      await click(t, 'Sleep timer');
      await t.tap(find.text('15 minutes'));
      await t.pumpAndSettle();
      await click(t, '1.0×');
      await t.tap(find.text('1.5×'));
      await t.pumpAndSettle();
      expect(button('1.5×'), findsOneWidget);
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
