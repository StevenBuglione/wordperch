import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/answer_pins.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/models.g.dart' show Home;
import 'package:wordperch_playground/data/book_questions.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/discovery.dart';
import 'package:wordperch_playground/domain/answer_part.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/book_ask/page.dart';
import 'package:wordperch_playground/reader/book_ask/round.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/library_session.dart';

import 'queue_fixture.dart';
import 'reader_study_test.dart' show fixture, body, reply;

const table = {
  'id': 'people',
  'kind': 'table',
  'title': 'People so far',
  'caption': 'Through Chapter 3',
  'columns': ['Name', 'First seen', 'Mentions'],
  'rows': [
    ['Mara', 'Chapter 11', '3'],
    ['Jory', 'Chapter 2', '10'],
  ],
};
const book = {
  'id': 'book',
  'title': 'The Lantern',
  'library': 'Stories',
  'progressPercent': 20,
  'coverPath': 'cover',
};

void main() {
  test(
    'the original reader pins are per account and per book and round-trip unmodified',
    () async {
      final store = MemoryStore();
      AnswerPins pins(String reader, String id) =>
          AnswerPins(store, Uri.parse('https://example.test/'), reader, id);
      final p = pins('r', 'book');
      const key = 'ask.pins.https://example.test.reader.r.book';
      store.data[key] = jsonEncode([table]);
      await p.load();
      expect(p.pinned(AnswerPart(table)), isTrue);
      final other = pins('reader2', 'book');
      await other.load();
      expect(other.parts, isEmpty);
      final sibling = pins('r', 'book-2');
      await sibling.load();
      expect(sibling.parts, isEmpty);
      await p.toggle(AnswerPart(table));
      expect(store.data[key], '[]');
      await p.toggle(AnswerPart(table));
      expect(jsonDecode(store.data[key]!), [table]);
      store.data[key] = 'bad';
      await expectLater(p.toggle(AnswerPart(table)), throwsFormatException);
      expect(store.data[key], 'bad');
    },
  );

  test('sort the chapter number, not its formatted label', () {
    final p = AnswerPart(table);
    expect(p.through, 3);
    expect(p.numeric(1), true);
    expect(p.sorted(1, false).first.first, 'Jory');
    expect(p.sorted(1, true).first.first, 'Mara');
    expect(p.sorted(2, true).first.first, 'Jory');
    expect(p.rows.first.first, 'Mara');
  });
  test('an unread feature never replaces the first book with progress', () {
    expect(
      homeOf({
        'featured': {...book, 'progressPercent': 0, 'id': 'other'},
        'reading': [book],
      }).askBook?.id,
      'book',
    );
    expect(homeOf({'featured': book}).askBook?.id, 'book');
    expect(homeOf(const {}).askBook, isNull);
  });

  test(
    'one-off choice does not trigger a request, carry into study or reuse an operation',
    () async {
      final sent = <Json>[];
      final api = fixture((r) async {
        final input = body(r);
        sent.add(input);
        return reply({'question': input['question'], 'title': 'Text'});
      }).api;
      final round = BookRound(BookQuestions(api, 'r', 'book'));
      addTearDown(round.dispose);
      round.select('source');
      expect(sent, isEmpty);
      await round.submit('What happened?');
      round.select('source');
      expect(sent.single['choice'], 'source');
      await round.submit('Quiz me');
      expect(round.study?['mode'], 'quiz');
      expect(round.study, isNot(contains('choice')));
      await round.submit('Who knows?');
      expect(sent.length, 2);
      expect(sent.last['choice'], isNull);
      expect(sent.last['previous'], 'Quiz me');
      expect(sent.last['operationId'], isNot(sent.first['operationId']));
    },
  );
  test(
    'stop discards a late answer and only an explicit retry reuses the operation',
    () async {
      final sent = <Json>[];
      final started = Completer<void>(), release = Completer<void>();
      final api = fixture((r) async {
        final input = body(r);
        sent.add(input);
        if (sent.length == 1) {
          started.complete();
          await release.future;
        }
        if (sent.length == 2) return reply({}, 503);
        return reply({'question': input['question'], 'title': 'Text'});
      }).api;
      final round = BookRound(BookQuestions(api, 'r', 'book'));
      addTearDown(round.dispose);
      final first = round.submit('What happened?');
      await started.future;
      round.stop();
      release.complete();
      await first;
      expect(round.answer, isNull);
      expect(round.loading, false);
      await round.submit('What happened?');
      expect(sent.length, 2);
      expect(round.error, isA<ApiFailure>());
      await round.retry();
      expect(sent.last, sent[1]);
      expect(sent.last['operationId'], isNot(sent.first['operationId']));
      expect(round.answer?.title, 'Text');
    },
  );

  for (final d in Display.values) {
    testWidgets('${d.name} book Ask, local draft and closed built views', (
      t,
    ) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      final sent = <Json>[];
      final api = fixture((r) async {
        if (!r.url.path.endsWith('/ask')) return reply({}, 404);
        final input = body(r);
        sent.add(input);
        return reply({
          'question': input['question'],
          'title': 'Characters',
          'parts': [
            table,
            {
              'id': 'mentions',
              'kind': 'chart',
              'title': 'Mentions',
              'bars': [
                {'label': 'Mara', 'value': 3},
              ],
            },
            {
              'id': 'places',
              'kind': 'glossary',
              'title': 'Glossary',
              'tabs': [
                {
                  'name': 'Places',
                  'entries': [
                    {'term': 'Bay', 'detail': 'A bay'},
                  ],
                },
              ],
            },
            {
              'id': 'when',
              'kind': 'chapters',
              'title': 'Timeline',
              'tabs': [
                {
                  'name': 'Chapters',
                  'entries': [
                    {'term': 'First', 'detail': 'The beginning'},
                    {'term': 'Second', 'detail': 'The end'},
                  ],
                },
              ],
            },
            {
              'id': 'practice',
              'kind': 'quiz',
              'title': 'Review',
              'quiz': [
                {
                  'question': 'Who?',
                  'choices': ['Jory', 'Mara'],
                  'answer': 0,
                  'explain': 'The lamp.',
                },
              ],
            },
            {
              'id': 'notes',
              'kind': 'notes',
              'title': 'My notes',
              'notes': [
                {'quote': 'The lamp', 'body': 'A promise'},
              ],
            },
            {'id': 'unknown', 'kind': 'unknown', 'title': 'Future view'},
          ],
        });
      }, display: d.couch).api;
      final session = LibrarySession(
        Access(api, browser: false),
        ReaderIdentity.fromJson({
          'id': 'r',
          'name': 'Reader',
          'role': 'reader',
        }),
      );
      addTearDown(session.dispose);
      await t.pumpWidget(
        MaterialApp(
          theme: ThemeData.dark(),
          home: DisplayScope(
            d.couch,
            child: BookAskPage(session, CatalogBook.fromJson(book), 'A draft?'),
          ),
        ),
      );
      await t.pumpAndSettle();
      expect(sent, isEmpty);
      expect(find.byType(TextField), d.couch ? findsNothing : findsOneWidget);
      await t.ensureVisible(find.text('Characters'));
      await t.pumpAndSettle();
      await t.tap(find.text('Characters'));
      await t.pumpAndSettle();
      expect(sent.single['question'], 'Who are the characters so far?');
      expect(find.text('People so far'), findsOneWidget);
      expect(find.text('The end'), findsOneWidget);
      expect(find.text('Refine'), d.couch ? findsNothing : findsNWidgets(7));
      expect(t.takeException(), isNull);
    });
  }
}

Discovery homeOf(Json value) => Discovery(
  Home.fromJson({
    'readerName': 'Reader',
    'canRead': true,
    'books': <Json>[],
    'notes': <Json>[],
    ...value,
  }),
);
