import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/study/evidence_people.dart';
import 'package:wordperch_playground/reader/study/narration.dart';
import 'package:wordperch_playground/reader/study/note_tabs.dart';
import 'package:wordperch_playground/reader/study/surface.dart';
import 'package:wordperch_playground/speech/speaker.dart';

import 'library_test.dart' show click;
import 'reader_study_test.dart'
    show fixture, reply, body, route, routeName, source, excerpt;
import 'review_test.dart' show button;

const _item = {
  'body': 'Who took the lamp?\n\nSana.\n\n#flashcard',
  'quote': 'Sana kept the lamp.',
  'kind': 'note',
  'bookId': 'book',
  'bookTitle': 'The Lamp',
  'id': 'abc',
  'revision': 1,
  'href': 'a#10',
};
final _page = {
  ...excerpt,
  'sources': [
    {
      ...source,
      'names': ['Sana', 'Ana'],
    },
  ],
  'blocks': [
    {
      'kind': 'Evidence',
      'sources': [0],
      'text': 'Sana kept the lamp.',
    },
    {
      'kind': 'Characters',
      'sources': [0],
    },
    {
      'kind': 'Question',
      'text': 'Which detail matters?',
      'sources': [0],
    },
  ],
};
final _quiz = {
  ...excerpt,
  'mode': 'quiz',
  'session': 'q1',
  'questions': [
    {
      'kind': 'Recall',
      'prompt': 'Who kept the lamp?',
      'why': 'Sana kept the lamp.',
      'source': 0,
      'options': ['Sana'],
      'correct': [0],
    },
    {
      'kind': 'Choice',
      'prompt': 'Which object did she keep?',
      'source': 0,
      'options': ['lamp', 'book'],
      'correct': [0],
      'why': 'Sana kept the lamp.',
    },
    {
      'kind': 'Sequence',
      'prompt': 'In what order?',
      'why': '',
      'source': 0,
      'options': ['Sana kept', 'Sana'],
      'correct': [1, 0],
    },
  ],
};

class _Speech implements Speaker {
  final said = <String>[];
  final completion = Completer<bool>();
  bool disposed = false;
  @override
  Future<List<SpeechVoice>> voices() async => [];
  @override
  Future<bool> speak(
    String text,
    double rate,
    String? voice,
    Boundary onWord, {
    bool deviceOnly = false,
  }) {
    expect(deviceOnly, isTrue);
    said.add(text);
    onWord(2, 4);
    return completion.future;
  }

  @override
  void dispose() {
    disposed = true;
  }

  @override
  void stop() {}
}

void main() {
  test(
    'narration is local, explicitly started, and ignores late completion after interrupt',
    () async {
      final speech = _Speech();
      final audio = StudyNarration(
        ['A book. A key.', 'Next.'],
        0,
        engine: () => speech,
      );
      expect(speech.said, isEmpty);
      final playing = audio.toggle();
      expect(speech.said, ['A book.']);
      expect(audio.word, (start: 2, end: 4));
      audio.pause();
      expect(speech.disposed, isTrue);
      expect(audio.paused, isTrue);
      speech.completion.complete(true);
      await playing;
      expect(audio.cursor, 0);
      expect(audio.playing, isFalse);
      expect(speech.said, ['A book.']);
      audio.move(1);
      expect(audio.paused, isFalse);
      audio.dispose();
    },
  );
  test(
    'practice uses the entry front, a different quote, or the longest word',
    () {
      expect(recallPrompt(_item), ('Who took the lamp?', 'Sana.'));
      expect(recallPrompt({'body': 'Late', 'quote': 'By moonlight.'}), (
        'Late',
        'By moonlight.',
      ));
      expect(recallPrompt({'body': 'By moonlight.'}), (
        'By _____.',
        'By moonlight.',
      ));
    },
  );
  testWidgets('a failed study shows the server’s words and asks again', (
    t,
  ) async {
    final preparations = <Json>[];
    final hold = Completer<void>();
    final repo = fixture((r) async {
      switch (routeName(r)) {
        case 'prepare':
          preparations.add(body(r));
          return reply({
            ...route,
            'operationId': preparations.last['operationId'],
          });
        case 'run':
          if (preparations.length > 1) await hold.future;
          return reply({
            'mode': 'error',
            'message': 'Claude is signed out. Sign in again.',
          });
        default:
          return reply({});
      }
    });
    final session = LibrarySession(
      Access(repo.api, browser: false),
      ReaderIdentity.fromJson({
        'id': 'user',
        'role': 'reader',
        'name': 'Reader',
      }),
    );
    addTearDown(session.dispose);
    await t.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: StudySurface(session, 'book', 'The Lamp', const {
            'mode': 'explain',
            'noteId': 'abc',
          }, onClose: () {}),
        ),
      ),
    );
    await t.pumpAndSettle();
    expect(find.text('Claude is signed out. Sign in again.'), findsOneWidget);
    expect(button('Use passages'), findsOneWidget);
    await t.tap(button('Try again'));
    await t.pump();
    await t.pump();
    expect(preparations.length, 2);
    await t.tap(button('Stop'));
    await t.pump();
    hold.complete();
    await t.pumpAndSettle();
    expect(find.text('Stopped. Nothing more will be sent.'), findsOneWidget);
    expect(preparations.length, 2);
    expect(preparations.last.containsKey('choice'), isFalse);
    await t.pumpWidget(const SizedBox.shrink());
  });
  for (final display in Display.values) {
    testWidgets('Evidence names and restored selection ${display.name}', (
      t,
    ) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(display.w, display.h);
      addTearDown(t.view.reset);
      final people = {
        for (var i = 0; i < 8; ++i) 'Reader $i': [0, 1],
      };
      var selected = 0;
      Future<void> show() async {
        await t.pumpWidget(
          MaterialApp(
            home: Scaffold(
              body: DisplayScope(
                display.couch,
                child: SingleChildScrollView(
                  child: EvidencePeople(
                    people,
                    'Reader $selected',
                    (i) => selected = i,
                  ),
                ),
              ),
            ),
          ),
        );
        await t.pumpAndSettle();
      }

      await show();
      expect(find.text('Reader 6'), findsNothing);
      await click(t, 'Show all 8');
      final last = find.text('Reader 7');
      await t.ensureVisible(last);
      await t.pumpAndSettle();
      await t.tap(last);
      expect(selected, 7);
      await t.pumpWidget(const SizedBox.shrink());
      await show();
      expect(find.text('Show all 8'), findsNothing);
      expect(last, findsOneWidget);
    });

    testWidgets('Notebook study and recap ${display.name}', (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(display.w, display.h);
      addTearDown(t.view.reset);
      final preparations = <Json>[], grades = <Json>[];
      var restored = 0;
      final repo = fixture((r) async {
        switch (routeName(r)) {
          case 'prepare':
            final data = body(r);
            preparations.add(data);
            return reply({
              ...route,
              'operationId': data['operationId'],
              'task': data['mode'],
            });
          case 'run':
            return reply(switch (preparations.last['mode']) {
              'quiz' => _quiz,
              'recap' => {..._page, 'mode': 'recap'},
              _ => _page,
            });
          case 'restore':
            restored++;
            if (restored == 1 && display == Display.phone) {
              return reply({'code': 'storage_unavailable'}, 503);
            }
            if (display == Display.small) {
              return reply({'code': 'provider_grant_required'}, 403);
            }
            return reply(_page);
          case 'study':
            grades.add(body(r));
            return reply({
              ..._quiz,
              'results': [true, false, true].take(grades.length).toList(),
            });
          case 'recap-scopes':
            return reply({
              'upTo': 3,
              'since': {'from': 2, 'to': 3},
              'current': {'from': 3, 'to': 3},
              'people': ['Sana'],
            });
          default:
            return reply({});
        }
      }, display: display.couch);
      final session = LibrarySession(
        Access(repo.api, browser: false),
        ReaderIdentity.fromJson({
          'id': 'user',
          'role': 'reader',
          'name': 'Reader',
        }),
      );
      addTearDown(session.dispose);
      Future<void> put(Widget child) async {
        await t.pumpWidget(
          MaterialApp(
            theme: ThemeData.dark(),
            home: Scaffold(body: DisplayScope(display.couch, child: child)),
          ),
        );
        await t.pumpAndSettle();
      }

      Future<void> tap(String name) async {
        final target = find.text(name).first;
        await t.ensureVisible(target);
        await t.pumpAndSettle();
        await t.tap(target);
        await t.pumpAndSettle();
      }

      await put(NoteTabs(session, _item, const Text('Note draft')));
      await tap('Practice');
      await click(t, 'Reveal answer');
      expect(find.text('Sana.'), findsOneWidget);
      await click(t, 'Try again');
      expect(preparations, isEmpty);
      await tap('Explain');
      expect(preparations.single['noteId'], 'abc');
      await tap('People');
      expect(find.text('Ana'), findsNothing);
      expect(find.text('Sana'), findsOneWidget);
      await tap('Simplify');
      expect(preparations.last['lens'], 'simple');
      await click(t, 'Test myself');
      if (display.couch) {
        expect(button('Type an answer'), findsNothing);
      } else {
        await click(t, 'Type an answer');
        await t.enterText(find.byType(TextField), 'local scratch');
      }
      await click(t, 'Reveal answer');
      await click(t, 'Got it');
      await click(t, 'Next question');
      await tap('book');
      await click(t, 'Next question');
      await tap('Sana');
      await tap('Sana kept');
      await tap('Check order');
      expect(grades.map((g) => g['picks']), [
        [0],
        [1],
        [1, 0],
      ]);
      expect(grades.toString(), isNot(contains('local scratch')));
      await click(t, 'See results');
      await click(t, 'Done');
      if (display == Display.phone) {
        expect(button('Try again'), findsNothing);
        await click(t, 'Restore review');
      }
      expect(restored, display == Display.phone ? 2 : 1);
      expect(preparations.length, 3);
      if (display == Display.small) {
        expect(button('Try again'), findsNothing);
        expect(button('Restore review'), findsNothing);
        expect(button('Test myself'), findsNothing);
      } else {
        expect(button('Test myself'), findsOneWidget);
      }
      await tap('Note');
      expect(find.text('Note draft'), findsOneWidget);
      await put(
        StudySurface(session, 'book', 'The Lamp', const {
          'mode': 'recap',
        }, onClose: () {}),
      );
      await tap('Detailed');
      await tap('Sana');
      expect(preparations.length, 3);
      await click(t, 'Recap');
      expect(preparations.last, containsPair('from', 2));
      expect(preparations.last, containsPair('person', 'Sana'));
      expect(preparations.last, containsPair('depth', 'deep'));
      expect(button('Quiz me'), findsOneWidget);
      await put(const SizedBox.shrink());
    });
  }
}
