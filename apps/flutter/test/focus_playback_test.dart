import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/domain/focus_line.dart';
import 'package:wordperch_playground/reader/focus/playback.dart';
import 'package:wordperch_playground/speech/online.dart';
import 'package:wordperch_playground/speech/speaker.dart';

class Speech implements Speaker {
  final result = Completer<bool>();
  late Boundary report;
  String? phrase;
  bool stopped = false;
  @override
  Future<bool> speak(
    String text,
    double rate,
    String? voice,
    Boundary onWord, {
    bool deviceOnly = false,
  }) {
    phrase = text;
    report = onWord;
    return result.future;
  }

  @override
  Future<List<SpeechVoice>> voices() async => [];
  @override
  void stop() {
    stopped = true;
  }

  @override
  void dispose() => stop();
}

class Online extends Speech implements OnlineSpeaker {
  @override
  late MayGoOnline mayGoOnline;
  @override
  bool online(String voice) => true;
  @override
  Future<bool> speak(
    String text,
    double rate,
    String? voice,
    Boundary onWord, {
    bool deviceOnly = false,
  }) async => await mayGoOnline() == OnlineAnswer.yes;
}

void main() {
  test('chapter estimates follow the scheduled groups, pauses and pace', () {
    final line = FocusLine('A slow, extraordinary day. Next one!');
    for (final words in [1, 3, 2, 1]) {
      for (final speed in [120, 350, 1200]) {
        for (final pause in [false, true]) {
          for (var at = 0; at <= line.length; at++) {
            var total = Duration.zero;
            for (var i = at; i < line.length; i += words) {
              total += line.delay(
                i,
                (i + words).clamp(i, line.length),
                speed,
                linger: pause,
              );
            }
            final left = line.timeLeft(at, words, speed, linger: pause);
            expect(
              left.inMilliseconds,
              closeTo(total.inMilliseconds, line.length),
            );
          }
        }
      }
    }
    expect(FocusLine('').timeLeft(0, 1, 300, linger: true), Duration.zero);
  });

  test('balanced phone splits preserve every original UTF-16 anchor', () {
    const source = '   a😀bcdefghij\n   short';
    final line = FocusLine(source, fits: (s) => s.length <= 7);
    expect(line.sample(0, 3), 'a😀bcd- efghij short');
    expect(line[0].start, 3);
    expect(line[0].end, line[1].start);
    expect(line.wordAt(0), 0);
    expect(line.wordAt(line[1].start), 1);
    expect(line.wordAt(line[1].end), 2);
    expect(line.wordAt(source.length), 2);
    expect(source.substring(line[0].start, line[1].end), 'a😀bcdefghij');
    expect(focusPivot('😀abc'), (start: 0, end: 2));
    expect(focusPivot('ae\u0301bc'), (start: 1, end: 3));
    expect(focusPivot('reading'), (start: 2, end: 3));
    expect(focusPivot('extraordinary'), (start: 3, end: 4));
    expect(FocusLine('   ').context(0), '');
  });
  test(
    'quoted punctuation, replay, sentence limits and grouping are stable',
    () {
      final line = FocusLine(
        '“Yes!” So, here we have butterflies; overhead. Quite. ${'x ' * 80}',
      );
      expect(line.next(0), 1);
      expect(line.context(3), 'So, here we have butterflies; overhead.');
      expect(line.previous(3), 0);
      expect(line.previous(4), 1);
      expect(line.next(8), 68);
      int ms(int index, [int count = 1, bool linger = true]) =>
          line.delay(index, index + count, 300, linger: linger).inMilliseconds;
      expect(ms(0), 400);
      expect(ms(0, 2), 600);
      expect(ms(5), 300);
      expect(ms(6), 400);
      expect(ms(6, 1, false), 200);
      expect(
        FocusLine('unfamiliar').delay(0, 1, 300, linger: true).inMilliseconds,
        260,
      );
    },
  );

  Future<ReadingSettings> preferences([bool speak = false]) =>
      ReadingSettings.open(
        'abc',
        read: (keys) async => {
          if (speak && keys.contains('reader.focusVoice'))
            'reader.focusVoice': 'on',
          'reader.focusWpm': '300',
        },
        write: (_) async {},
      );

  testWidgets(
    'pause and rotation retain the anchor and advance only the new clock',
    (t) async {
      final settings = await preferences();
      final ends = <int>[];
      var done = 0;
      final p = FocusPlayback(
        settings,
        progress: (_, e) => ends.add(e),
        changed: () {},
        done: () => done++,
      );
      const source = 'abcdxyz okay. Next';
      p.layout(FocusLine(source, fits: (w) => w.length <= 5), 0);
      expect(p.word, 'abcd-');
      expect(p.wordNear(source.length), 'Next');
      expect(ends, isEmpty);
      p.play();
      await t.pump(const Duration(milliseconds: 200));
      expect(p.word, 'xyz');
      p.layout(FocusLine(source), p.position);
      expect(p.word, 'abcdxyz');
      p.stop();
      await t.pump(const Duration(seconds: 1));
      expect(ends, [4]);
      p.layout(FocusLine(source), 0, accessible: true);
      expect(p.word, 'abcdxyz okay.');
      expect(p.sentence(1), 14);
      p.play();
      await t.pump(const Duration(milliseconds: 799));
      expect(ends, [4]);
      await t.pump(const Duration(milliseconds: 1));
      expect(p.word, 'Next');
      expect(p.sentence(1), isNull);
      await t.pump(const Duration(milliseconds: 200));
      expect(ends, [4, 14, 18]);
      expect(done, 1);
      expect(p.playing, isFalse);
    },
  );
  testWidgets('a chapter that ends inside the text stops the words there', (
    t,
  ) async {
    final settings = await preferences();
    const source = 'One two three.\n\nChapter 2\n\nFour five.';
    final next = source.indexOf('Chapter');
    final ends = <int>[];
    var done = 0;
    final p =
        FocusPlayback(
            settings,
            progress: (_, e) => ends.add(e),
            changed: () {},
            done: () => done++,
          )
          ..endAfter = ((offset) => offset < next ? next : null)
          ..layout(FocusLine(source), 0)
          ..play();
    await t.pump(const Duration(seconds: 5));
    expect((done, p.playing, ends.last), (1, false, source.indexOf('.') + 1));
    expect(p.word, endsWith('three.'));
    p
      ..select(next)
      ..play();
    for (var i = 0; i < 50 && p.playing; i++) {
      await t.pump(const Duration(milliseconds: 200));
    }
    expect((done, ends.last), (2, source.length));
  });
  test(
    'late speech cannot move a paused book or complete a different chapter',
    () async {
      final settings = await preferences(true);
      final engine = Speech();
      final ends = <int>[];
      final p = FocusPlayback(
        settings,
        engine: () => engine,
        progress: (_, e) => ends.add(e),
        changed: () {},
        done: () => fail('no completion'),
      );
      p.layout(FocusLine('One  two. Next'), 0);
      expect(engine.phrase, isNull);
      p.play();
      expect(engine.phrase, 'One  two.');
      engine.report(5, 9);
      expect(p.word, 'two.');
      p.stop();
      p.layout(FocusLine('New chapter'), 0);
      engine.report(5, 8);
      engine.result.complete(true);
      await Future<void>.delayed(Duration.zero);
      expect(p.word, 'New');
      expect(ends, [5]);
      expect(engine.stopped, isTrue);
    },
  );
  for (final answer in [null, OnlineAnswer.no, OnlineAnswer.private]) {
    testWidgets('speech that fails with $answer says so once and moves on', (
      tester,
    ) async {
      final settings = await preferences(true);
      final engine = answer == null ? Speech() : Online();
      final told = <OnlineAnswer?>[], ends = <int>[];
      final p = FocusPlayback(
        settings,
        engine: () => engine,
        mayGoOnline: () async => answer!,
        fellSilent: told.add,
        progress: (_, e) => ends.add(e),
        changed: () {},
        done: () {},
      );
      p.layout(FocusLine('One two three four. Next'), 0);
      p.play();
      if (answer == null) engine.result.complete(false);
      await tester.pump();
      expect(settings.focusVoice, isFalse);
      expect(p.playing, isTrue);
      expect(p.position, 0);
      await tester.pump(const Duration(seconds: 1));
      expect(ends, isNotEmpty);
      expect(p.position, greaterThan(0));
      expect(told, [answer]);
      p.stop();
    });
  }
}
