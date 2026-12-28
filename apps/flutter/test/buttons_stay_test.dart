import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/offline/notes.dart';
import 'package:wordperch_playground/domain/test_me.dart';
import 'package:wordperch_playground/reader/pending_notes.dart';
import 'package:wordperch_playground/reader/test_me/couch/telling.dart';
import 'package:wordperch_playground/reader/test_me/run.dart';
import 'package:wordperch_playground/speech/dictation.dart';

import 'queue_fixture.dart';
import 'support/couch.dart';
import 'support/phone_tour.dart';
import 'support/test_rounds.dart';

class _LateHearing implements Dictation {
  final Completer<bool> hears = Completer();
  int listened = 0;

  @override
  Future<bool> available() => hears.future;

  @override
  Future<String?> listen() async {
    listened++;
    return null;
  }

  @override
  void stop() {}

  @override
  void cancel() {}
}

TestRound _ownWords() {
  final whole = sampleRound();
  bool told(TestQuestion one) => one.kind == TestKind.words;
  return TestRound.of(whole.id, [
    ...whole.questions.where(told),
    ...whole.questions.where((one) => !told(one)),
  ], whole.chapters)!;
}

Map<String, dynamic> _change(String id) => {
  'id': id,
  'bookId': 'test',
  'body': 'The tide turned early',
  'kind': 'change',
  'expectedRevision': 2,
};

class _Notes extends NoteQueue {
  _Notes(MemoryStore store) : super(store, 'mara', () async => false, _never);
  static Future<Map<String, dynamic>?> _never(Map<String, dynamic> _) async =>
      null;
  int sent = 0;

  @override
  Future<void> reload() async => sent++;

  Future<void> show() async {
    await storage.refresh();
    await legacy.refresh();
    changes();
  }
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('on a TV, OK does what the lit button said when "Say" joins', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: const Size(1920, 1080), tv: true, (
      tour,
    ) async {
      final hearing = _LateHearing(), reading = ScrollController();
      addTearDown(reading.dispose);
      final run = TestRun(SampleRounds(), 'test', _ownWords());
      addTearDown(run.dispose);
      await tour.show(
        CouchTelling(run, reading, changed: () {}, speech: hearing),
      );
      final couch = Couch(tester), lit = couch.focused;
      expect(lit, 'Show me the passage');
      expect(find.text('Say it in your own words'), findsNothing);
      hearing.hears.complete(true);
      await tour.settle();
      expect(find.text('Say it in your own words'), findsWidgets);
      expect(couch.focused, lit);
      await tester.sendKeyEvent(Remote.select, platform: 'android');
      await tour.settle(4);
      expect(hearing.listened, 0);
      expect(run.turn.telling, isNot(TellingStep.asks));
    });
  });

  for (final (name, screen) in const [
    ('a phone', Size(402, 874)),
    ('a wide page', Size(1366, 900)),
  ]) {
    testWidgets('on $name, "Send now" keeps a finger as older changes join', (
      tester,
    ) async {
      await PhoneTour.run(tester, screen: screen, (tour) async {
        final store = MemoryStore(), notes = _Notes(store);
        store.data[notes.storage.key] = jsonEncode([_change('n')]);
        await notes.show();
        await tour.show(Material(child: PendingNotes(notes, 'Mara')));
        final finger = await tester.startGesture(
          tester.getCenter(find.text('Send now')),
        );
        await tester.pump(const Duration(milliseconds: 50));
        store.data[notes.legacy.key] = jsonEncode([_change('older')]);
        await notes.show();
        await tour.settle(4);
        expect(find.text('Review'), findsOneWidget);
        await finger.up();
        await tour.settle(4);
        expect(notes.sent, 1);
        notes.dispose();
      });
    });
  }
}
