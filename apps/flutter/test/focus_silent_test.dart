import 'package:flutter/semantics.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/focus/stage.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/speech/online.dart';

import 'support/phone_tour.dart';
import 'support/tv_sofa.dart';

const _lines = {
  null: 'This device couldn’t read aloud. Check its installed voices.',
  OnlineAnswer.no:
      'Nothing is read aloud, because this browser has only online voices.',
  OnlineAnswer.private:
      'This book is private, and this browser has no voice of its own.',
};

const _voiceOn = {'reader.focusVoice': 'on', 'reader.way': 'focus'};

void _noVoice(WidgetTester tester) {
  const voice = MethodChannel('wordperch/speech');
  final platform = tester.binding.defaultBinaryMessenger;
  platform.setMockMethodCallHandler(
    voice,
    (call) async => throw PlatformException(code: 'no voice'),
  );
  addTearDown(() => platform.setMockMethodCallHandler(voice, null));
}

Future<void> _saysWhy(PhoneTour tour, ReadingSession r) async {
  final tester = tour.tester, begun = r.offset;
  expect(r.focus, isTrue);
  expect(r.look.focusVoice, isTrue);
  r.playback.play();
  await tour.settle(10);
  expect(r.look.focusVoice, isFalse);
  expect(r.playing, isTrue);
  for (final MapEntry(key: answer, value: line) in _lines.entries) {
    if (answer != null) r.onFocusSilent!(answer);
    await tour.settle(10);
    expect(find.text(line), findsOneWidget);
    expect(_spokenAtOnce(tester, line), isTrue);
  }
  await tester.pump(const Duration(seconds: 2));
  expect(r.offset, greaterThan(begun));
  r.pause();
  await tester.pump(const Duration(seconds: 6));
  await tour.settle();
}

bool _spokenAtOnce(WidgetTester tester, String line) {
  SemanticsNode? node = tester.getSemantics(find.text(line));
  while (node != null) {
    if (node.flagsCollection.isLiveRegion) return true;
    node = node.parent;
  }
  return false;
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final MapEntry(key: name, value: screen) in const {
    'a phone': Size(402, 874),
    'a computer': Size(1440, 900),
  }.entries) {
    testWidgets('Focus on $name says why the voice is silent and moves on', (
      tester,
    ) async {
      _noVoice(tester);
      await PhoneTour.run(
        tester,
        (tour) async {
          await tour.show(ReadingPage(tour.session, tour.book, null));
          await tour.settle(60);
          final stage = tester.widget<FocusStage>(find.byType(FocusStage));
          await _saysWhy(tour, stage.r);
        },
        screen: screen,
        settings: _voiceOn,
      );
    });
  }

  testWidgets('Focus on a TV says why the voice is silent and moves on', (
    tester,
  ) async {
    _noVoice(tester);
    await TvSofa.run(tester, (sofa) async {
      await sofa.open();
      sofa.controls.setMode(ReadingWay.focus);
      await sofa.tour.settle();
      await _saysWhy(sofa.tour, sofa.controls.r);
    }, settings: _voiceOn);
  });
}
