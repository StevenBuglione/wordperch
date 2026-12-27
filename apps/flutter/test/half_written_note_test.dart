import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/note_drafts.dart';
import 'package:wordperch_playground/data/notes.dart';
import 'package:wordperch_playground/data/offline/notes.dart';
import 'package:wordperch_playground/reader/annotation_editor.dart';
import 'package:wordperch_playground/reader/note_comparison.dart';

import 'queue_fixture.dart';
import 'support/phone_tour.dart';

const _owner = 'https://books.example.reader.ann';
const _before = 'The lamp was lit.', _after = 'The lamp was lit. Who by?';
const _back = 'Your unsaved text is back.';
const _screens = {
  'phone': Size(402, 874),
  'tablet': Size(834, 1194),
  'computer': Size(1280, 860),
};

Annotation _note({String body = _before, int revision = 3}) =>
    Annotation.fromJson({
      'id': 'note-1',
      'bookId': 'test',
      'quote': 'The gate stood open.',
      'body': body,
      'href': 'chapter-1',
      'start': 40,
      'end': 60,
      'chapter': 1,
      'revision': revision,
    });

Passage _passage([int start = 0]) => (
  book: 'test',
  href: 'chapter-1',
  text: 'The gate stood open. Nobody came through it.',
  start: start,
  end: start + 20,
  chapter: 1,
);

class _Desk {
  final store = MemoryStore();
  final sent = <Map<String, dynamic>>[];
  bool changed = false;
  Completer<void>? slow;

  Iterable<dynamic> get kept => switch (store.data['notes.drafts.$_owner']) {
    final String raw => jsonDecode(raw) as List,
    _ => const [],
  };

  http.Response? _answer(http.BaseRequest request) {
    if (request is! http.Request || request.method == 'GET') return null;
    final body = jsonDecode(request.body);
    if (body is! Map<String, dynamic> || !body.containsKey('body')) return null;
    sent.add(body);
    return changed
        ? http.Response('{"code":"note_changed"}', 409)
        : http.Response(
            jsonEncode({
              ..._json(_note(body: body['body'] as String, revision: 4)),
            }),
            200,
            headers: {'content-type': 'application/json; charset=utf-8'},
          );
  }

  static Map<String, Object?> _json(Annotation note) => {
    'id': note.id,
    'bookId': note.bookId,
    'quote': note.quote,
    'body': note.body,
    'href': note.href,
    'start': note.start,
    'end': note.end,
    'revision': note.revision,
  };

  Future<void> open(PhoneTour tour, {Annotation? note, Passage? at}) async {
    final notes = tour.session.notes..drafts = NoteDrafts(store, _owner);
    await tour.show(AnnotationEditor(notes, original: note, passage: at));
  }

  Future<void> tour(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour) body, {
    Size screen = const Size(402, 874),
  }) => PhoneTour.run(
    tester,
    body,
    screen: screen,
    replies: {
      '*': (http.BaseRequest request) async {
        final answer = _answer(request);
        if (answer != null) await slow?.future;
        return answer;
      },
    },
  );
}

Finder get _field => find.byType(TextField).hitTestable().first;
String _text(WidgetTester tester) =>
    tester.widget<TextField>(_field).controller!.text;

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final MapEntry(key: name, value: screen) in _screens.entries) {
    testWidgets('a note left half-written on a $name comes back once, and '
        'Discard removes it', (tester) async {
      final desk = _Desk();
      await desk.tour(tester, screen: screen, (tour) async {
        await desk.open(tour, note: _note());
        expect(find.textContaining(_back), findsNothing);
        await tester.enterText(_field, _after);
        await tester.pump(const Duration(milliseconds: 900));
        expect(desk.kept, isEmpty);
        await tester.pump(const Duration(milliseconds: 200));
        expect(desk.kept.single, containsPair('front', _after));
      });
      expect(desk.sent, isEmpty);
      await desk.tour(tester, screen: screen, (tour) async {
        await desk.open(tour, note: _note());
        expect(_text(tester), _after);
        expect(find.text(_back), findsOneWidget);
        await tour.tap('Discard');
        expect(_text(tester), _before);
        expect(find.text(_back), findsNothing);
        await tester.pump(const Duration(seconds: 2));
        expect(desk.kept, isEmpty);
      });
      expect(desk.sent, isEmpty);
    });
  }

  testWidgets('the words are kept at once when the app goes away', (
    tester,
  ) async {
    final desk = _Desk();
    await desk.tour(tester, (tour) async {
      await desk.open(tour, note: _note());
      await tester.enterText(_field, _after);
      tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
      await tester.pump(const Duration(milliseconds: 20));
      expect(desk.kept.single, containsPair('front', _after));
      tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    });
  });

  testWidgets('who writes on without a pause is kept every five seconds', (
    tester,
  ) async {
    final desk = _Desk();
    await desk.tour(tester, (tour) async {
      await desk.open(tour, note: _note());
      final field = tester.widget<TextField>(_field).controller!;
      for (var letter = 1; letter <= 24; letter++) {
        field.text = '$_before ${'a' * letter}';
        await tester.pump(const Duration(milliseconds: 500));
        final kept = desk.kept.firstOrNull as Map?;
        expect(kept?['front'], switch (letter) {
          < 10 => null,
          < 20 => '$_before ${'a' * 10}',
          _ => '$_before ${'a' * 20}',
        }, reason: 'after $letter letters');
      }
    });
  });

  testWidgets('Save removes what was kept', (tester) async {
    final desk = _Desk();
    await desk.tour(tester, (tour) async {
      await desk.open(tour, note: _note());
      await tester.enterText(_field, _after);
      await tester.pump(const Duration(seconds: 2));
      expect(desk.kept, hasLength(1));
      await tour.tap('Save');
      expect(desk.sent.single['body'], _after);
      expect(desk.kept, isEmpty);
    });
  });

  testWidgets('the words are kept before Save waits for the last letters', (
    tester,
  ) async {
    final desk = _Desk();
    await desk.tour(tester, (tour) async {
      await desk.open(tour, note: _note());
      String field(String text) =>
          tester.widget<TextField>(_field).controller!.text = text;
      field(_after);
      final save = tester.getCenter(find.text('Save').hitTestable());
      expect(desk.kept, isEmpty);
      desk.slow = Completer();
      await tester.tapAt(save);
      expect(desk.kept.single, containsPair('front', _after));
      desk.slow!.complete();
      await tour.settle(8);
      expect(desk.kept, isEmpty);
    });
  });

  testWidgets('words that come while it saves are saved as well', (
    tester,
  ) async {
    final desk = _Desk()..slow = Completer();
    const more = '$_after Nobody knew.';
    await desk.tour(tester, (tour) async {
      await desk.open(tour, note: _note());
      await tester.enterText(_field, _after);
      await tester.tap(find.text('Save').hitTestable());
      await tester.pump(const Duration(milliseconds: 200));
      tester.widget<TextField>(_field).controller!.text = more;
      desk.slow!.complete();
      await tour.settle(8);
      expect(desk.sent.map((it) => it['body']), [_after, more]);
      expect(desk.sent.map((it) => it['expectedRevision']), [3, 4]);
      expect(find.byType(AnnotationEditor), findsNothing);
      expect(desk.kept, isEmpty);
    });
  });

  testWidgets('who writes on while it saves keeps the editor and the words', (
    tester,
  ) async {
    final desk = _Desk();
    await desk.tour(tester, (tour) async {
      await desk.open(tour, note: _note());
      await tester.enterText(_field, _after);
      final field = tester.widget<TextField>(_field).controller!;
      desk.slow = Completer();
      await tester.tap(find.text('Save').hitTestable());
      for (final more in ['$_after Nobody', '$_after Nobody knew.']) {
        await tester.pump(const Duration(milliseconds: 200));
        field.text = more;
        final answered = desk.slow!;
        desk.slow = Completer();
        answered.complete();
        await tester.pump(const Duration(milliseconds: 200));
      }
      desk.slow = null;
      await tour.settle(4);
      expect(desk.sent, hasLength(2));
      expect(find.textContaining('Your current text is still'), findsWidgets);
      expect(desk.kept.single, containsPair('front', '$_after Nobody knew.'));
      await tour.tap('Save');
      expect(desk.sent.last['body'], '$_after Nobody knew.');
      expect(desk.sent.last['expectedRevision'], 4);
      expect(find.byType(AnnotationEditor), findsNothing);
      expect(desk.kept, isEmpty);
    });
  });

  testWidgets('Discard on the way out removes it, Keep writing doesn’t', (
    tester,
  ) async {
    final desk = _Desk();
    await desk.tour(tester, (tour) async {
      await desk.open(tour, note: _note());
      await tester.enterText(_field, _after);
      await tester.pump(const Duration(seconds: 2));
      await tester.binding.handlePopRoute();
      await tour.settle(4);
      await tour.tap('Keep writing');
      expect(desk.kept, hasLength(1));
      await tester.binding.handlePopRoute();
      await tour.settle(4);
      await tour.tap('Discard');
      expect(desk.kept, isEmpty);
    });
  });

  testWidgets('a new note comes back at the same place only', (tester) async {
    final desk = _Desk();
    await desk.tour(tester, (tour) async {
      await desk.open(tour, at: _passage());
      await tester.enterText(_field, 'Who opened it?');
      await tester.pump(const Duration(seconds: 2));
      expect(desk.kept.single, containsPair('quote', 'The gate stood open.'));
    });
    await desk.tour(tester, (tour) async {
      await desk.open(tour, at: _passage(21));
      expect(_text(tester), isEmpty);
      expect(find.text(_back), findsNothing);
    });
    await desk.tour(tester, (tour) async {
      await desk.open(tour, at: _passage());
      expect(_text(tester), 'Who opened it?');
      expect(find.text(_back), findsOneWidget);
      final id = (desk.kept.single as Map)['id'];
      await tour.tap('Save');
      expect(desk.sent.single['body'], 'Who opened it?');
      expect(desk.sent.single['id'], id);
      expect(desk.kept, isEmpty);
    });
  });

  testWidgets('the text of a note deleted elsewhere comes back where it was', (
    tester,
  ) async {
    final desk = _Desk();
    await desk.tour(tester, (tour) async {
      await desk.open(tour, note: _note());
      await tester.enterText(_field, _after);
      await tester.pump(const Duration(seconds: 2));
    });
    await desk.tour(tester, (tour) async {
      const long = 'It rained all night by the river wall. x The gate stood op';
      await desk.open(
        tour,
        at: (
          book: 'test',
          href: 'chapter-1',
          text: '$long and more',
          start: 40,
          end: 60,
          chapter: 1,
        ),
      );
      expect(_text(tester), _after);
      await tour.tap('Save');
      expect(desk.sent.single['id'], isNot('note-1'));
      expect(desk.kept, isEmpty);
    });
  });

  testWidgets('a note changed elsewhere since says so and loses neither text', (
    tester,
  ) async {
    final desk = _Desk();
    await desk.tour(tester, (tour) async {
      await desk.open(tour, note: _note());
      await tester.enterText(_field, _after);
      await tester.pump(const Duration(seconds: 2));
    });
    desk.changed = true;
    await desk.tour(tester, (tour) async {
      final notes = tour.session.notes;
      final queue = notes.queue = NoteQueue(
        desk.store,
        _owner,
        () async => false,
        notes.submit,
      );
      await desk.open(tour, note: _note(body: 'From the TV.', revision: 5));
      expect(_text(tester), _after);
      expect(find.textContaining('has changed elsewhere'), findsOneWidget);
      await tour.tap('Save');
      expect(desk.sent.single['expectedRevision'], 3);
      expect(find.byType(NoteComparison), findsOneWidget);
      expect(queue.waiting.single, containsPair('body', _after));
      expect(desk.kept, isEmpty);
      notes.queue = null;
      queue.dispose();
    });
  });
}
