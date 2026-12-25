import 'dart:math' as math;

import 'package:flutter/semantics.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/adding/queue.dart';
import 'package:wordperch_playground/data/adding/shown.dart';
import 'package:wordperch_playground/domain/arrival.dart';
import 'package:wordperch_playground/reader/adding/batch.dart';
import 'package:wordperch_playground/reader/adding/card.dart';
import 'package:wordperch_playground/reader/adding/details.dart';
import 'package:wordperch_playground/reader/adding/question.dart';
import 'package:wordperch_playground/reader/front/library_page.dart';
import 'package:wordperch_playground/reader/front/seated_cover.dart';
import 'package:wordperch_playground/reader/front/series_page.dart';
import 'package:wordperch_playground/reader/front/series_place.dart';

import 'support/adding_door.dart';
import 'support/front_library.dart';
import 'support/phone_tour.dart';

const _phone = Size(402, 874);

const _series = ArrivalFit([
  FitChange(FitKind.series, 'The Harbour Novels', id: 's1', number: 4),
], undo: true);

const _where = BookQuestion('q1', QuestionAbout.series, [
  BookChoice('c1', 'The Harbour Novels', number: 6),
  BookChoice('c2', 'The Clock Quarter', number: 3),
]);

const _who = BookQuestion('q2', QuestionAbout.author, [
  BookChoice('c1', 'Jo Park', books: 1),
  BookChoice('c2', 'Lena Park', books: 2),
]);

class _Visit {
  _Visit(this.tour, this.door, this.files, this.queue);
  final PhoneTour tour;
  final AddingStandIn door;
  final PaperFiles files;
  final AddingQueue queue;

  Future<void> pick(List<String> names) async {
    files.next = [for (final name in names) PaperFile(name)];
    await tour.tap('Add books');
    await tour.tester.pump(const Duration(seconds: 2));
    await tour.settle();
  }
}

Future<void> _visit(
  WidgetTester tester,
  AddingStandIn door,
  Future<void> Function(_Visit visit) body, {
  int books = 30,
  double textScale = 1,
  String appearance = 'DARK',
  Size screen = _phone,
  Map<String, Object?> saga = const {},
  Map<String, Object?> found = const {},
}) {
  final server = FrontServer(
    books == 0 ? [] : FrontServer.shelf(books),
    saga: saga,
    found: found,
  );
  return PhoneTour.run(
    tester,
    screen: screen,
    textScale: textScale,
    appearance: appearance,
    replies: {'*': server.call},
    (tour) async {
      final files = PaperFiles();
      final session = tour.session;
      final queue = AddingQueue(
        door,
        files,
        ShownArrivals(null, 'ada'),
        arrived: session.refresh,
      );
      session.takeBooks(queue);
      await tour.settle();
      await tour.tap('Library');
      await body(_Visit(tour, door, files, queue));
    },
  );
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('a book lands in Library and says where it went', (tester) async {
    final door = AddingStandIn(
      landings: const {
        'crossing.epub': Landing(title: 'The Winter Crossing', fit: _series),
      },
    );
    await _visit(tester, door, (visit) async {
      door.checked = false;
      await visit.pick(['crossing.epub']);
      expect(find.text('Almost there.'), findsOneWidget);
      door.checked = true;
      await tester.pump(const Duration(seconds: 1));
      await visit.tour.settle();
      expect(find.text('The Winter Crossing'), findsWidgets);
      expect(
        find.bySemanticsLabel('Added to The Harbour Novels, book 4'),
        findsOneWidget,
      );
      await visit.tour.tap('Undo');
      await visit.tour.settle();
      expect(find.text('On your shelf.'), findsOneWidget);
      expect(find.text('Undo'), findsNothing);
      expect(door.said, contains('undo a1'));
    });
  });

  testWidgets('a book flies to its place in the series', (tester) async {
    final door = AddingStandIn(
      landings: const {
        'crossing.epub': Landing(title: 'The Winter Crossing', fit: _series),
      },
    );
    await _visit(
      tester,
      door,
      saga: {
        'books': [
          for (var i = 1; i < 4; i++)
            {
              ...FrontServer.book(i, status: 'finished', percent: 100),
              'number': i,
            },
          {
            ...FrontServer.book(4, title: 'The Winter Crossing'),
            'id': 'book-a1',
            'number': 4,
          },
        ],
      },
      (visit) async {
        await visit.pick(['crossing.epub']);
        await tester.tap(
          find.bySemanticsLabel('Added to The Harbour Novels, book 4'),
        );
        await tester.pump();
        expect(SeriesPlace.awaited.value, 'book-a1');
        final flying = find.byElementPredicate((element) {
          final widget = element.widget;
          return widget is SeatedCover &&
              widget.book.id == 'book-a1' &&
              widget.widest == widget.height * 2 / 3 &&
              element.findAncestorWidgetOfExactType<ArrivalCard>() == null;
        });
        expect(tester.getSize(flying).height, greaterThan(130));
        final heights = <double>[];
        for (var i = 0; i < 300 && SeriesPlace.awaited.value != null; i++) {
          expect(flying, findsOneWidget);
          heights.add(tester.getCenter(flying).dy);
          await tester.pump(const Duration(milliseconds: 16));
        }
        expect(SeriesPlace.awaited.value, isNull);
        await visit.tour.settle(24);
        expect(flying, findsNothing);
        expect(find.byType(SeriesFace), findsOneWidget);
        final place = SeriesPlace.onScreen(
          tester.element(find.byType(SeriesFace)),
          book: 'book-a1',
        )!;
        expect((Offset.zero & _phone).contains(place.center), isTrue);
        expect(heights.reduce(math.max), lessThan(place.center.dy + 12));
        expect(heights.last, closeTo(place.center.dy, 4));
      },
    );
  });

  testWidgets('nothing flies to a series that can’t show the book yet', (
    tester,
  ) async {
    final door = AddingStandIn(
      landings: const {
        'crossing.epub': Landing(title: 'The Winter Crossing', fit: _series),
      },
    );
    await _visit(
      tester,
      door,
      saga: {
        'books': [
          for (var i = 1; i < 4; i++)
            {
              ...FrontServer.book(i, status: 'finished', percent: 100),
              'number': i,
            },
        ],
      },
      (visit) async {
        await visit.pick(['crossing.epub']);
        await tester.tap(
          find.bySemanticsLabel('Added to The Harbour Novels, book 4'),
        );
        await tester.pump();
        expect(SeriesPlace.awaited.value, 'book-a1');
        await tester.pump(const Duration(milliseconds: 700));
        expect(find.byType(SeriesFace), findsOneWidget);
        for (var i = 0; i < 30; i++) {
          await tester.pump(const Duration(milliseconds: 16));
        }
        expect(
          find.descendant(
            of: find.byType(Overlay).first,
            matching: find.byWidgetPredicate(
              (widget) => widget is SeatedCover && widget.book.id == 'book-a1',
            ),
          ),
          findsNothing,
        );
        await visit.tour.settle(30);
        expect(SeriesPlace.awaited.value, isNull);
      },
    );
  });

  testWidgets('a new card is in view even from far down', (tester) async {
    await _visit(tester, AddingStandIn(), (visit) async {
      final page = tester.state<ScrollableState>(
        find
            .descendant(
              of: find.byType(FrontLibrary),
              matching: find.byType(Scrollable),
            )
            .first,
      );
      page.position.jumpTo(600);
      await visit.tour.settle();
      expect(page.position.pixels, 600);
      await visit.pick(['plain.epub']);
      expect(page.position.pixels, 0);
      expect(find.byType(ArrivalCard).hitTestable(), findsOneWidget);
    });
  });

  testWidgets('a server out of reach leaves the line and waits', (
    tester,
  ) async {
    final door = AddingStandIn();
    await _visit(tester, door, (visit) async {
      door.reachable = false;
      await visit.pick(['river.epub']);
      expect(
        find.text('Your server is out of reach. This goes on by itself.'),
        findsOneWidget,
      );
      expect(find.text('0.0 of 2.3 MB'), findsOneWidget);
      door.reachable = true;
      await tester.pump(const Duration(seconds: 31));
      await tester.pump(const Duration(seconds: 2));
      expect(find.text('On your shelf.'), findsOneWidget);
    });
  });

  testWidgets('a locked book says why and can be cleared', (tester) async {
    final door = AddingStandIn(
      landings: const {
        'watch.epub': Landing(problem: ArrivalProblem.protected),
      },
    );
    await _visit(tester, door, (visit) async {
      await visit.pick(['watch.epub']);
      expect(find.textContaining('Locked by the shop'), findsOneWidget);
      expect(find.text('Read'), findsNothing);
      await visit.tour.tap('OK');
      await visit.tour.settle();
      expect(find.byType(ArrivalCard), findsNothing);
      expect(door.items, isEmpty);
    });
  });

  testWidgets('a series is chosen with one tap', (tester) async {
    final door = AddingStandIn(
      landings: const {
        'quay.epub': Landing(
          title: 'The Glass Quay',
          question: _where,
          answered: _series,
        ),
      },
    );
    await _visit(tester, door, (visit) async {
      await visit.pick(['quay.epub']);
      expect(find.text('Where does it belong?'), findsOneWidget);
      expect(find.text('The Glass Quay, by Mae Linden'), findsOneWidget);
      expect(find.text('Read it now'), findsOneWidget);
      await tester.tap(find.bySemanticsLabel('The Harbour Novels, As book 6'));
      await visit.tour.settle();
      expect(door.said, contains('answer a1 c1'));
      expect(find.byType(QuestionBody), findsNothing);
      expect(find.text('Undo'), findsOneWidget);
    });
  });

  testWidgets('on its own closes a series question at once', (tester) async {
    final door = AddingStandIn(
      landings: const {'quay.epub': Landing(question: _where)},
    );
    await _visit(tester, door, (visit) async {
      await visit.pick(['quay.epub']);
      await visit.tour.tap('On its own');
      await visit.tour.settle();
      expect(door.said, contains('answer a1 null'));
      expect(find.text('On your shelf.'), findsOneWidget);
    });
  });

  testWidgets('someone else is looked for in the same card', (tester) async {
    final door = AddingStandIn(
      landings: const {
        'hours.epub': Landing(authors: ['J. Park'], question: _who),
      },
    );
    await _visit(tester, door, (visit) async {
      await visit.pick(['hours.epub']);
      expect(find.text('Is J. Park one of these?'), findsOneWidget);
      expect(find.text('You have two writers it could be.'), findsOneWidget);
      await visit.tour.tap('Someone else');
      await visit.tour.settle();
      expect(find.text('Who is J. Park?'), findsOneWidget);
      expect(
        tester.widget<TextField>(find.byType(TextField)).controller!.text,
        'J. Park',
      );
      await visit.tour.tap('Leave it as it is');
      await visit.tour.settle();
      expect(door.said, contains('answer a1 null'));
    });
  });

  testWidgets('one offer is asked about in the singular', (tester) async {
    const one = BookQuestion('q3', QuestionAbout.author, [
      BookChoice('Jo Park', 'Jo Park', books: 1),
    ], subject: 'J. Park');
    final door = AddingStandIn(
      landings: const {
        'hours.epub': Landing(
          title: 'Small Hours',
          authors: ['Nora Vale', 'J. Park'],
          question: one,
        ),
      },
    );
    Map<String, Object?> writer(String name) => {
      'id': name,
      'name': name,
      'books': 2,
      'read': 0,
      'status': 'unread',
    };
    final found = {
      'books': FrontServer.shelf(3),
      'series': [writer('The Park Mysteries')],
      'authors': [writer('J. Park'), writer('Jo Park'), writer('Lena Park')],
    };
    await _visit(tester, door, found: found, (visit) async {
      await visit.pick(['hours.epub']);
      expect(find.text('Is this J. Park?'), findsOneWidget);
      expect(find.text('Small Hours, by Nora Vale, J. Park'), findsOneWidget);
      await visit.tour.tap('Someone else');
      await visit.tour.settle();
      expect(
        tester.widget<TextField>(find.byType(TextField)).controller!.text,
        'J. Park',
      );
      Finder row(String name) => find.descendant(
        of: find.byType(QuestionBody),
        matching: find.text(name),
      );
      expect(row('Lena Park'), findsOneWidget);
      expect(row('2 books'), findsOneWidget);
      expect(row('The Park Mysteries'), findsNothing);
      expect(row('Tide 1'), findsNothing);
      await visit.tour.tap('Lena Park, 2 books');
      await visit.tour.settle();
      expect(door.said, contains('answer a1 Lena Park'));
    });
  });

  testWidgets('two series of one name differ by their books', (tester) async {
    const twins = BookQuestion('q4', QuestionAbout.series, [
      BookChoice('s1', 'The Harbour Novels', number: 7, books: 5),
      BookChoice('s2', 'The Harbour Novels', number: 7, books: 1),
    ]);
    final door = AddingStandIn(
      landings: const {'quay.epub': Landing(question: twins)},
    );
    await _visit(tester, door, (visit) async {
      await visit.pick(['quay.epub']);
      expect(find.text('5 books'), findsOneWidget);
      expect(find.text('1 book'), findsOneWidget);
      expect(find.text('As book 7'), findsNothing);
    });
  });

  testWidgets('a book that was refused isn’t offered again', (tester) async {
    final refused = FrontServer.shelf(30).first;
    final question = BookQuestion('q5', QuestionAbout.book, [
      BookChoice('${refused['id']}', '${refused['title']}'),
    ]);
    final door = AddingStandIn(
      landings: {
        'again.epub': Landing(title: '${refused['title']}', question: question),
      },
    );
    await _visit(tester, door, (visit) async {
      await visit.pick(['again.epub']);
      expect(find.text('Is it this one?'), findsOneWidget);
      await visit.tour.tap('A different book');
      await visit.tour.settle();
      expect(find.text('Which book is it?'), findsOneWidget);
      expect(
        find.descendant(
          of: find.byType(QuestionBody),
          matching: find.byWidgetPredicate(
            (widget) => widget is Text && widget.data == refused['title'],
          ),
        ),
        findsNothing,
      );
    });
  });

  testWidgets('a swiped question waits in the book’s details', (tester) async {
    final door = AddingStandIn(
      landings: const {
        'quay.epub': Landing(title: 'The Glass Quay', question: _where),
      },
    );
    await _visit(tester, door, (visit) async {
      await visit.pick(['quay.epub']);
      await tester.drag(find.byType(ArrivalCard), const Offset(-380, 0));
      await visit.tour.settle();
      await tester.pump(const Duration(seconds: 1));
      expect(find.byType(ArrivalCard), findsNothing);
      final item = visit.queue.arrivals.single;
      expect(visit.queue.ofBook(item.book!.id)!.asks, isTrue);
    });
  });

  testWidgets('holding a card on its way can stop it', (tester) async {
    final door = AddingStandIn();
    await _visit(tester, door, (visit) async {
      door.reachable = false;
      await visit.pick(['river.epub']);
      await tester.longPress(find.byType(ArrivalCard));
      await visit.tour.settle();
      await visit.tour.tap('Stop adding');
      expect(find.byType(ArrivalCard), findsNothing);
      door.reachable = true;
      await tester.pump(const Duration(seconds: 31));
      await tester.pump(const Duration(seconds: 2));
      expect(door.items, isEmpty);
      await visit.pick(['hill.epub']);
      await tester.longPress(find.byType(ArrivalCard));
      await visit.tour.settle();
      expect(find.text('Stop adding'), findsNothing);
    });
  });

  testWidgets('many on their way are stopped together', (tester) async {
    final door = AddingStandIn();
    await _visit(tester, door, (visit) async {
      door.reachable = false;
      await visit.pick([for (var i = 0; i < 5; i++) 'book$i.epub']);
      expect(
        find.byWidgetPredicate(
          (widget) =>
              widget is Semantics &&
              widget.properties.customSemanticsActions?.containsKey(
                    const CustomSemanticsAction(label: 'Stop adding'),
                  ) ==
                  true,
        ),
        findsOneWidget,
      );
      await tester.longPress(find.byType(BatchCard));
      await visit.tour.settle();
      await visit.tour.tap('Stop adding');
      expect(find.byType(BatchCard), findsNothing);
      expect(find.byType(BatchPage), findsNothing);
    });
  });

  testWidgets('a card can be put away without a swipe', (tester) async {
    await _visit(tester, AddingStandIn(), (visit) async {
      await visit.pick(['river.epub']);
      const act = CustomSemanticsAction(label: 'Put away');
      final node = find.byWidgetPredicate(
        (widget) =>
            widget is Semantics &&
            widget.properties.customSemanticsActions?.containsKey(act) == true,
      );
      tester.widget<Semantics>(node).properties.customSemanticsActions![act]!();
      await visit.tour.settle();
      expect(find.byType(ArrivalCard), findsNothing);
    });
  });

  testWidgets('many books share one card and ask in turn', (tester) async {
    final door = AddingStandIn(
      landings: const {
        'b.epub': Landing(title: 'Quay', question: _where, answered: _series),
        'c.epub': Landing(problem: ArrivalProblem.protected),
        'd.epub': Landing(
          title: 'Small Hours',
          authors: ['J. Park'],
          question: _who,
        ),
      },
    );
    await _visit(tester, door, (visit) async {
      await visit.pick(['a.epub', 'b.epub', 'c.epub', 'd.epub', 'e.epub']);
      expect(find.byType(ArrivalCard), findsNothing);
      expect(find.text('4 books added'), findsOneWidget);
      expect(
        find.text('2 have a question  ·  1 couldn’t be added'),
        findsOneWidget,
      );
      await tester.tap(find.byType(BatchCard));
      await visit.tour.settle();
      expect(find.byType(BatchPage), findsOneWidget);
      await tester.tap(find.text('Where does it belong?'));
      await visit.tour.settle();
      expect(find.text('1 of 2'), findsOneWidget);
      await tester.tap(find.bySemanticsLabel('The Harbour Novels, As book 6'));
      await visit.tour.settle();
      expect(find.text('2 of 2'), findsOneWidget);
      await tester.tap(find.bySemanticsLabel('Lena Park, 2 books'));
      await visit.tour.settle();
      expect(find.byType(QuestionSheet), findsNothing);
      expect(visit.queue.cards.single.asking, isEmpty);
      expect(find.text('1 couldn’t be added'), findsOneWidget);
    });
  });

  testWidgets('details say where each came from and take a change', (
    tester,
  ) async {
    final door = AddingStandIn(
      landings: const {'river.epub': Landing(title: 'river gate')},
    );
    await _visit(tester, door, (visit) async {
      await visit.pick(['river.epub']);
      await visit.tour.tap('More');
      await visit.tour.settle();
      await tester.tap(find.text('Book details'));
      await visit.tour.settle();
      expect(find.byType(AddedDetailsPage), findsOneWidget);
      expect(find.bySemanticsLabel('Published, 2008, From the file'), findsOne);
      await tester.tap(
        find.bySemanticsLabel('Title, river gate, From the file'),
      );
      await visit.tour.settle();
      await tester.enterText(find.byType(TextField), 'The River Gate');
      await visit.tour.tap('Save');
      await visit.tour.settle();
      expect(door.said, contains('write a1 title The River Gate'));
      expect(
        find.bySemanticsLabel('Title, The River Gate, Changed by you'),
        findsOneWidget,
      );
      await tester.tap(find.bySemanticsLabel('Series, Add'));
      await visit.tour.settle();
      await tester.enterText(find.byType(TextField).first, 'The Gates');
      await tester.enterText(find.byType(TextField).last, '1,5');
      await visit.tour.tap('Save');
      await visit.tour.settle();
      expect(door.said, contains('write a1 number 1.5'));
      expect(find.text('The Gates, book 1.5'), findsOneWidget);
    });
  });

  testWidgets('a book others hang on can’t be made private', (tester) async {
    final door = AddingStandIn()..joined = true;
    await _visit(tester, door, (visit) async {
      await visit.pick(['river.epub']);
      await visit.tour.tap('More');
      await visit.tour.settle();
      await tester.tap(find.text('Book details'));
      await visit.tour.settle();
      await visit.tour.tap('Everyone can see it');
      expect(
        find.text(
          'Other copies hang on this book, so it can’t be private again.',
        ),
        findsOneWidget,
      );
      await tester.pump(const Duration(seconds: 8));
    });
  });

  testWidgets('the first book of an empty library has its card', (
    tester,
  ) async {
    await _visit(tester, AddingStandIn(everyone: false), books: 0, (
      visit,
    ) async {
      await visit.pick(['river.epub']);
      expect(find.byType(ArrivalCard), findsOneWidget);
      expect(find.text('Only you'), findsOneWidget);
      expect(find.text('No books yet'), findsNothing);
    });
  });

  testWidgets('who may not add sees no plus', (tester) async {
    await _visit(tester, AddingStandIn(mayAdd: false), (visit) async {
      expect(find.bySemanticsLabel('Add books'), findsNothing);
    });
  });

  for (final (scale, look) in [(1.0, 'PAPER'), (3.1, 'DARK'), (3.1, 'PAPER')]) {
    testWidgets('everything fits at $scale in $look', (tester) async {
      final door = AddingStandIn(
        everyone: false,
        landings: const {
          'a.epub': Landing(title: 'The Winter Crossing', fit: _series),
          'b.epub': Landing(title: 'The Glass Quay', question: _where),
        },
      );
      await _visit(tester, door, textScale: scale, appearance: look, (
        visit,
      ) async {
        await visit.pick(['a.epub']);
        expect(find.byType(ArrivalCard), findsOneWidget);
        await visit.queue.putAway(visit.queue.cards.single.id);
        await visit.tour.settle();
        await visit.pick(['b.epub']);
        expect(find.byType(QuestionBody), findsOneWidget);
        await visit.queue.putAway(visit.queue.cards.single.id);
        await visit.tour.settle();
        await visit.pick(['a.epub', 'b.epub', 'c.jpg']);
        expect(find.byType(BatchCard), findsOneWidget);
        await tester.tap(find.byType(BatchCard));
        await visit.tour.settle();
        expect(find.byType(BatchPage), findsOneWidget);
      });
    });
  }
}
