import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/notebook.dart';
import 'package:wordperch_playground/data/notes.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/tv_note.dart';
import 'package:wordperch_playground/speech/dictation.dart';

import 'reader_study_test.dart' show fixture, body, reply;

class FakePrompt implements Dictation {
  final attempts = <Completer<String?>>[];
  bool ended = false;
  @override
  Future<bool> available() async => true;
  @override
  Future<String?> listen() {
    final pending = Completer<String?>();
    attempts.add(pending);
    return pending.future;
  }

  @override
  void cancel() {
    ended = true;
  }
}

const quote = 'The lamp was lit.';

void main() {
  test(
    'the introduction is clipped to the same complete passage for save and handoff',
    () {
      final words = '${'a' * 550} ${'b' * 80}';
      expect(tvExcerpt(words), 'a' * 550);
      expect(tvExcerpt('${'a' * 599}🍎'), 'a' * 599);
      expect(tvExcerpt(quote), quote);
    },
  );

  for (final mode in ['hand off', 'cancel', 'save', 'retry', 'no speech']) {
    testWidgets('TV note $mode', (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = const Size(1920, 1080);
      addTearDown(t.view.reset);
      final calls = <Json>[];
      final fake = FakePrompt();
      final started = Completer<void>();
      final result = Completer<String?>();
      final release = Completer<void>();
      final api = fixture((r) async {
        final input = body(r);
        calls.add(input);
        final draft = mode == 'hand off' || mode == 'no speech';
        expect(
          r.url.path,
          '/api/v2/display/books/book/${draft ? "note-drafts" : "notes"}',
        );
        if (mode == 'retry' && calls.length == 1) return reply({}, 503);
        started.complete();
        await release.future;
        return reply({...input, 'bookId': 'book'}, 201);
      }, display: true).api;
      final notes = Notebook(Annotations(api, 'display'));
      await t.pumpWidget(
        MaterialApp(
          theme: ThemeData.dark(),
          home: Builder(
            builder: (context) => Scaffold(
              body: TextButton(
                onPressed: () async {
                  result.complete(
                    await showDialog<String>(
                      context: context,
                      barrierDismissible: false,
                      builder: (_) => DisplayScope(
                        true,
                        child: TvNote(
                          notes,
                          'book',
                          'section',
                          2,
                          100,
                          quote,
                          speech: mode == 'no speech' ? null : fake,
                        ),
                      ),
                    ),
                  );
                },
                child: const Text('Open'),
              ),
            ),
          ),
        ),
      );
      Future<void> tap(String label) async {
        await t.tap(find.text(label));
        await t.pumpAndSettle();
      }

      await tap('Open');
      expect(calls, isEmpty);
      if (mode == 'cancel') {
        await t.binding.handlePopRoute();
        await t.pumpAndSettle();
        expect(fake.ended, isTrue);
        fake.attempts.single.complete('Discard');
        await t.pump();
        expect(calls, isEmpty);
        expect(await result.future, isNull);
        return;
      }
      if (mode != 'no speech') {
        expect(find.text('Listening. Say your note.'), findsOneWidget);
        fake.attempts.single.complete(null);
        await t.pumpAndSettle();
        expect(find.text('Save note'), findsNothing);
        await tap('Say it again');
        fake.attempts.last.complete('  Remember the promise.  ');
        await t.pumpAndSettle();
        expect(find.text('Remember the promise.'), findsOneWidget);
      } else {
        expect(find.text('Say it again'), findsNothing);
      }
      expect(calls, isEmpty);
      if (mode == 'retry') await tap('Save note');
      await tap(
        mode == 'hand off' || mode == 'no speech'
            ? 'Finish on my phone'
            : 'Save note',
      );
      expect(started.isCompleted, isTrue);
      expect(calls.length, mode == 'retry' ? 2 : 1);
      expect(calls.first, calls.last);
      expect(
        calls.last['body'],
        mode == 'no speech' ? '' : 'Remember the promise.',
      );
      expect(calls.last['start'], 100);
      expect(calls.last['end'], 100 + quote.length);
      expect(calls.last['quote'], quote);
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      expect(result.isCompleted, isFalse);
      release.complete();
      await t.pumpAndSettle();
      expect(result.isCompleted, isTrue);
      expect(await result.future, isNotEmpty);
      expect(t.takeException(), isNull);
    });
  }
}
