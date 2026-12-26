import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/arrival.dart';
import 'package:wordperch_playground/domain/book_facts.dart';
import 'package:wordperch_playground/domain/record_search.dart';
import 'package:wordperch_playground/reader/adding/find_record.dart';
import 'package:wordperch_playground/reader/adding/question.dart';
import 'package:wordperch_playground/reader/market/plugins_page.dart';

import 'support/adding_door.dart';
import 'support/adding_visit.dart';
import 'support/phone_tour.dart';

const _source = 'Made-up Library';

const _poems = BookQuestion('q1', QuestionAbout.record, [
  BookChoice(
    'r1',
    'Poems',
    authors: ['W. B. Yeats'],
    published: '1895',
    source: _source,
  ),
  BookChoice(
    'r2',
    'Poems',
    authors: ['Emily Dickinson'],
    published: '1890-11-12',
    source: _source,
  ),
  BookChoice(
    'r3',
    'Poems',
    authors: ['Oscar Wilde'],
    published: '1881',
    source: _source,
  ),
], subject: 'Poems');

const _more = RecordsFound(
  's1',
  [
    BookChoice(
      'r1',
      'Poems',
      authors: ['Wilfred Owen'],
      published: '1920',
      source: _source,
    ),
    BookChoice(
      'r2',
      'Collected Poems',
      authors: ['Alan Seeger'],
      published: '1916',
      source: 'County Shelf',
    ),
  ],
  silent: ['Quiet Archive'],
);

const _asking = Landing(
  title: 'Poems',
  authors: [],
  question: _poems,
  lookup: BookLookup(BookIdentity.asking),
);

List<String> _searches(AddingStandIn door) => [
  ...door.said.where((one) => one.startsWith('search')),
];

Future<void> _details(AddingVisit visit) async {
  await visit.tour.tap('More');
  await visit.tour.settle();
  await visit.tour.tester.tap(find.text('Book details'));
  await visit.tour.settle();
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('a book can be read while it is looked up', (tester) async {
    final door = AddingStandIn(
      landings: const {
        'river.epub': Landing(
          title: 'The River Gate',
          lookup: BookLookup(BookIdentity.looking),
        ),
      },
    );
    await visitAdding(tester, door, (visit) async {
      await visit.pick(['river.epub']);
      expect(
        find.text('On your shelf. Looking for its details.'),
        findsOneWidget,
      );
      expect(find.text('Read'), findsOneWidget);
      door.learn('a1', const BookLookup(BookIdentity.certain));
      await tester.pump(const Duration(seconds: 4));
      await visit.tour.settle();
      expect(find.text('Its details are in.'), findsOneWidget);
      expect(find.text('Undo'), findsNothing);
      door.learn(
        'a1',
        const BookLookup(BookIdentity.certain),
        fit: const ArrivalFit([
          FitChange(FitKind.series, 'The Harbour Novels', number: 4),
        ], undo: true),
      );
      await visit.queue.look();
      await visit.tour.settle();
      expect(find.text('Undo'), findsOneWidget);
    });
  });

  testWidgets('which book it is takes one tap', (tester) async {
    final door = AddingStandIn(landings: const {'poems.epub': _asking});
    await visitAdding(tester, door, (visit) async {
      await visit.pick(['poems.epub']);
      expect(find.text('Which book is this?'), findsOneWidget);
      expect(find.text('The file only says “Poems”.'), findsOneWidget);
      await tester.tap(find.bySemanticsLabel('Emily Dickinson, 1890'));
      await visit.tour.settle();
      expect(door.said, contains('answer a1 r2'));
      expect(find.byType(QuestionBody), findsNothing);
      expect(find.text('Its details are in.'), findsOneWidget);
    });
  });

  testWidgets('none of these looks by title, author or ISBN', (tester) async {
    final door = AddingStandIn(landings: const {'poems.epub': _asking})
      ..records = _more;
    await visitAdding(tester, door, (visit) async {
      await visit.pick(['poems.epub']);
      await visit.tour.tap('None of these');
      await visit.tour.settle();
      final asked = find.descendant(
        of: find.byType(QuestionBody),
        matching: find.byType(TextField),
      );
      expect(_searches(door).last, 'search a1 Poems / null');
      expect(
        find.bySemanticsLabel(
          'Collected Poems, Alan Seeger, 1916, from County Shelf',
        ),
        findsOneWidget,
      );
      expect(find.text('No answer from Quiet Archive right now.'), findsOne);
      await tester.enterText(asked.last, 'Owen');
      await visit.tour.tap('Look');
      await visit.tour.settle();
      expect(_searches(door).last, 'search a1 Poems / Owen');
      await tester.enterText(asked.first, '0-306-40615-3');
      await visit.tour.tap('Look');
      await visit.tour.settle();
      expect(_searches(door).last, 'search a1 Poems / Owen');
      expect(
        find.text('That ISBN isn’t complete. Check the number.'),
        findsOneWidget,
      );
      await tester.enterText(asked.first, '0-306-40615-2');
      await tester.testTextInput.receiveAction(TextInputAction.search);
      await visit.tour.settle();
      expect(_searches(door).last, 'search a1 0306406152');
      await visit.tour.tap('Poems, Wilfred Owen, 1920, from $_source');
      expect(door.said, contains('answer a1 r1'));
      expect(find.byType(QuestionBody), findsNothing);
    });
  });

  testWidgets('a search that finds nothing says what to try', (tester) async {
    final door = AddingStandIn(landings: const {'poems.epub': _asking});
    await visitAdding(tester, door, (visit) async {
      await visit.pick(['poems.epub']);
      await visit.tour.tap('None of these');
      await visit.tour.settle();
      expect(find.textContaining('Nothing was found.'), findsOneWidget);
      await visit.tour.tap('Leave it as it is');
      await visit.tour.settle();
      expect(door.said, contains('answer a1 null'));
      expect(
        find.text('On your shelf. Nothing more was found about it.'),
        findsOneWidget,
      );
    });
  });

  testWidgets('a book nothing is known about can be found by hand', (
    tester,
  ) async {
    final door = AddingStandIn(
      mayLookUp: true,
      landings: const {
        'ledger.epub': Landing(
          title: 'ledger_v3',
          authors: [],
          lookup: BookLookup(BookIdentity.unknown),
        ),
      },
    )..records = _more;
    await visitAdding(tester, door, (visit) async {
      await visit.pick(['ledger.epub']);
      await _details(visit);
      expect(find.text('Nothing more was found'), findsOneWidget);
      expect(find.bySemanticsLabel('Look for it yourself'), findsOneWidget);
      await visit.tour.tap('Look for it yourself');
      expect(find.byType(FindRecord), findsOneWidget);
      expect(_searches(door), isEmpty);
      await visit.tour.tap('Look');
      await visit.tour.settle();
      await visit.tour.tap('Poems, Wilfred Owen, 1920, from $_source');
      expect(find.byType(FindRecord), findsNothing);
      expect(find.text('Nothing more was found'), findsNothing);
      expect(door.said, contains('answer a1 r1'));
    });
  });

  testWidgets('a lookup nobody answered says so and can be tried again', (
    tester,
  ) async {
    final door = AddingStandIn(
      mayLookUp: true,
      landings: const {
        'ledger.epub': Landing(
          lookup: BookLookup(
            BookIdentity.unknown,
            silent: ['Quiet Archive'],
            unreached: true,
          ),
        ),
      },
    );
    await visitAdding(tester, door, (visit) async {
      await visit.pick(['ledger.epub']);
      expect(
        find.text('On your shelf. The lookup couldn’t be reached.'),
        findsOneWidget,
      );
      await _details(visit);
      expect(find.text('The lookup couldn’t be reached'), findsOneWidget);
      expect(find.textContaining('No answer from Quiet Archive.'), findsOne);
      expect(find.text('Nothing more was found'), findsNothing);
      expect(find.text('Add another place to look'), findsNothing);
      await visit.tour.tap('Try again');
      expect(door.said, contains('look a1'));
      expect(find.text('The lookup couldn’t be reached'), findsNothing);
    });
  });

  testWidgets('one answer of nothing is enough to say so', (tester) async {
    final door = AddingStandIn(
      mayLookUp: true,
      landings: const {
        'ledger.epub': Landing(
          lookup: BookLookup(BookIdentity.unknown, silent: ['Quiet Archive']),
        ),
      },
    );
    await visitAdding(tester, door, (visit) async {
      await visit.pick(['ledger.epub']);
      expect(
        find.text('On your shelf. Nothing more was found about it.'),
        findsOneWidget,
      );
      await _details(visit);
      expect(find.text('Nothing more was found'), findsOneWidget);
      expect(
        find.textContaining('No answer from Quiet Archive right now.'),
        findsOne,
      );
      expect(find.text('Try again'), findsOneWidget);
    });
  });

  for (final state in ['owner', 'standard']) {
    testWidgets('only an admin can add another place to look: $state', (
      tester,
    ) async {
      final door = AddingStandIn(
        landings: const {
          'ledger.epub': Landing(lookup: BookLookup(BookIdentity.unknown)),
        },
      );
      await visitAdding(tester, door, state: state, (visit) async {
        await visit.pick(['ledger.epub']);
        await _details(visit);
        expect(find.text('Look for it yourself'), findsOneWidget);
        expect(
          find.text('Add another place to look'),
          state == 'owner' ? findsOneWidget : findsNothing,
        );
        if (state != 'owner') return;
        await visit.tour.tap('Add another place to look');
        expect(find.byType(PluginsBody), findsOneWidget);
      });
    });
  }

  testWidgets('found details name their source and can all be dropped', (
    tester,
  ) async {
    final page = Uri.parse('https://books.example/1');
    final door = AddingStandIn(
      mayLookUp: true,
      landings: const {
        'river.epub': Landing(
          title: 'The River Gate',
          lookup: BookLookup(BookIdentity.certain),
        ),
      },
    );
    door.details['a1'] = BookFacts([
      const BookFact('title', 'The River Gate', editable: true),
      BookFact(
        'description',
        'A lamp goes out.',
        origin: FactOrigin.source,
        source: _source,
        link: page,
        editable: true,
      ),
      BookFact(
        'Set in',
        'A northern harbour',
        origin: FactOrigin.source,
        source: _source,
        link: page,
      ),
    ]);
    await visitAdding(tester, door, (visit) async {
      await visit.pick(['river.epub']);
      await _details(visit);
      expect(find.text('From $_source'), findsNWidgets(2));
      expect(find.text('Set in'), findsOneWidget);
      await tester.scrollUntilVisible(
        find.text('Go back to the file’s own details'),
        200,
        scrollable: find.byType(Scrollable).last,
      );
      expect(find.text('See it at $_source'), findsOneWidget);
      expect(find.text('It’s a different book'), findsOneWidget);
      await visit.tour.tap('Look it up again');
      expect(door.said, contains('look a1'));
      expect(find.text('Looking…'), findsOneWidget);
      final kept = door.details.remove('a1')!;
      await visit.queue.look();
      await visit.tour.settle();
      expect(find.text('Set in'), findsOneWidget);
      door.details['a1'] = kept;
      door.learn('a1', const BookLookup(BookIdentity.certain));
      await visit.queue.look();
      await visit.tour.settle();
      expect(find.text('Looking…'), findsNothing);
      await visit.tour.tap('Go back to the file’s own details');
      expect(find.textContaining('You can’t undo this.'), findsOneWidget);
      expect(door.said, isNot(contains('back a1')));
      await visit.tour.tap('Go back');
      await visit.tour.settle();
      expect(door.said, contains('back a1'));
      expect(find.text('From $_source'), findsNothing);
      expect(find.text('Look it up again'), findsOneWidget);
    });
  });

  for (final (closed, note) in [
    (
      LookupClosed.keptFromAi,
      'This book is private from AI, so it isn’t looked up. '
          'You can change that in the book’s menu.',
    ),
    (
      LookupClosed.unsaid,
      'This book can’t be looked up. You can type in what you know.',
    ),
  ]) {
    for (final lookup in [null, ...BookIdentity.values]) {
      testWidgets('a book that is ${closed.name} says so after $lookup', (
        tester,
      ) async {
        final door = AddingStandIn(
          mayLookUp: true,
          landings: {
            'river.epub': Landing(
              title: 'The River Gate',
              lookup: lookup == null ? null : BookLookup(lookup),
              closed: closed,
            ),
          },
        );
        await visitAdding(tester, door, (visit) async {
          await visit.pick(['river.epub']);
          await _details(visit);
          expect(find.text('Look for it yourself'), findsNothing);
          await tester.scrollUntilVisible(
            find.text(note),
            200,
            scrollable: find.byType(Scrollable).last,
          );
          expect(find.text('Look it up again'), findsNothing);
          expect(find.text('It’s a different book'), findsNothing);
          expect(
            find.textContaining('AI'),
            closed == LookupClosed.keptFromAi ? findsOneWidget : findsNothing,
          );
        });
      });
    }
  }

  testWidgets('a book made private meanwhile stops offering to look', (
    tester,
  ) async {
    final door = AddingStandIn(
      mayLookUp: true,
      landings: const {
        'river.epub': Landing(lookup: BookLookup(BookIdentity.certain)),
      },
    );
    await visitAdding(tester, door, (visit) async {
      await visit.pick(['river.epub']);
      door.close('a1', LookupClosed.keptFromAi);
      await _details(visit);
      await tester.scrollUntilVisible(
        find.textContaining('private from AI'),
        200,
        scrollable: find.byType(Scrollable).last,
      );
      expect(find.text('Look it up again'), findsNothing);
    });
  });

  testWidgets('found details have plain names and no numbers of a source', (
    tester,
  ) async {
    const from = FactOrigin.source;
    final door = AddingStandIn(
      landings: const {'river.epub': Landing(title: 'The River Gate')},
    );
    door.details['a1'] = const BookFacts(
      [
        BookFact('title', 'The River Gate', editable: true),
        BookFact('date', '2008-04-01'),
        BookFact('subtitle', 'A novel', origin: from, source: _source),
        BookFact('firstPublished', 1999, origin: from, source: _source),
        BookFact('pages', 312, origin: from, source: _source),
        BookFact('subjects', ['Ferries'], origin: from, source: _source),
      ],
      identifiers: [
        BookFact('isbn', '9780000000002'),
        BookFact('made-up-work', 'w1', origin: from, source: _source),
      ],
    );
    await visitAdding(tester, door, (visit) async {
      await visit.pick(['river.epub']);
      await _details(visit);
      await tester.scrollUntilVisible(
        find.text('9780000000002'),
        200,
        scrollable: find.byType(Scrollable).last,
      );
      for (final name in ['Subtitle', 'First published', 'Pages', 'Subjects']) {
        expect(find.text(name), findsOneWidget);
      }
      expect(find.text('w1'), findsNothing);
    });
  });

  testWidgets('without any source nothing offers to look', (tester) async {
    await visitAdding(tester, AddingStandIn(), (visit) async {
      await visit.pick(['river.epub']);
      expect(find.text('On your shelf.'), findsOneWidget);
      await _details(visit);
      expect(find.text('Look it up again'), findsNothing);
      expect(find.text('Nothing more was found'), findsNothing);
    });
  });

  for (final (scale, look) in [(1.0, 'PAPER'), (3.1, 'DARK'), (3.1, 'PAPER')]) {
    testWidgets('looking up fits at $scale in $look', (tester) async {
      final door = AddingStandIn(
        mayLookUp: true,
        landings: const {
          'poems.epub': _asking,
          'ledger.epub': Landing(
            title: 'ledger_v3',
            lookup: BookLookup(BookIdentity.unknown),
          ),
        },
      )..records = _more;
      await visitAdding(tester, door, textScale: scale, appearance: look, (
        visit,
      ) async {
        await visit.pick(['poems.epub']);
        await visit.tour.tap('None of these');
        expect(find.byType(FindRecord), findsOneWidget);
        expect(find.text('Which book is this?').hitTestable(), findsOneWidget);
        await visit.queue.putAway(visit.queue.cards.single.id);
        await visit.tour.settle();
        await visit.pick(['ledger.epub']);
        await visit.tour.tap('More');
        await visit.tour.tap('Book details');
        await visit.tour.tap('Look for it yourself');
        await visit.tour.tap('Look');
        await visit.tour.settle();
        expect(find.byType(HitRow), findsNWidgets(2));
      });
    });
  }
}
