import 'package:flutter/semantics.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart' show Json;
import 'package:wordperch_playground/data/bookmarks.dart';
import 'package:wordperch_playground/data/notes.dart';
import 'package:wordperch_playground/reader/annotation_editor.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/contents/panel.dart';
import 'package:wordperch_playground/reader/contents/rows.dart';
import 'package:wordperch_playground/reader/contents/sheet.dart';
import 'package:wordperch_playground/reader/debrief.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';

import 'support/phone_tour.dart';

const _river = 'Only the river had changed.';
const _tide = 'The tide had turned, and the boat knew it before they did.';

List<String> _rows(WidgetTester tester) => [
  for (final row in tester.widgetList<PlaceRow>(find.byType(PlaceRow)))
    row.entry.quote,
];

class _Reading {
  _Reading(this.tour, this.r, this.deleted, this.notes, this.marks);
  final PhoneTour tour;
  final ReadingSession r;
  final List<String> deleted;
  final List<Annotation> notes;
  final Bookmark marks;
  bool about = false;

  WidgetTester get tester => tour.tester;

  Future<void> contents([String? tab]) async {
    await tester.tapAt(const Offset(350, 822));
    await tour.settle(12);
    await tour.tap('Contents');
    if (tab != null) await tour.tap(tab);
  }

  Future<List<Annotation>> stored() => r.notes.all('test');
  Future<List<Bookmark>> kept() => Bookmarks(tour.api, 'test').list();

  Future<void> hold(String words) async {
    final finger = await tester.startGesture(
      tester.getCenter(find.textContaining(words).last),
    );
    await tour.settle(8);
    await finger.up();
    await tour.settle(10);
  }
}

Future<void> _read(
  WidgetTester tester,
  Future<void> Function(_Reading read) body, {
  SampleNovel? novel,
  int many = 0,
  Json? debrief,
}) async {
  final deleted = <String>[];
  final book = novel ?? SampleNovel();
  late _Reading reading;
  await PhoneTour.run(
    tester,
    (tour) async {
      final notes = [
        for (final (section, quote, body) in const [
          (1, _river, 'Compare with the pilot.'),
          (4, _tide, ''),
        ])
          if (novel == null)
            await tour.session.notes.create(
              'test',
              href: 'abcdefghi'[section],
              text: book.text(book.titles[section]),
              start: book.text(book.titles[section]).indexOf(quote),
              end:
                  book.text(book.titles[section]).indexOf(quote) + quote.length,
              body: body,
              chapter: section + 1,
            ),
      ];
      final far = book.text(book.titles[7]);
      final mark = await Bookmarks(
        tour.api,
        'test',
      ).add('h', far.length ~/ 2, far);
      final chapters = [
        ...'abcdefghij'.split(''),
        for (var i = 10; i < many; i++) 'c$i',
      ];
      for (var i = 0; i < many; i++) {
        final words = book.text(book.titles[i]);
        await Bookmarks(tour.api, 'test').add(chapters[i], 90, words);
        await tour.session.notes.create(
          'test',
          href: chapters[i],
          text: words,
          start: 120,
          end: 170,
          body: '',
          chapter: i + 1,
        );
      }
      await tour.show(
        ReadingPage(
          tour.session,
          tour.book,
          null,
          about: () => reading.about = true,
        ),
      );
      await tour.settle(60);
      final r = tester.widget<PageBody>(find.byType(PageBody)).reader;
      reading = _Reading(tour, r, deleted, notes, mark);
      await body(reading);
    },
    screen: const Size(402, 874),
    novel: book,
    settings: const {'reader.turn': 'slide', 'reader.layout': 'pages'},
    replies: _Deletes(deleted, debrief),
  );
}

class _Deletes extends MapBaseReplies {
  _Deletes(this.seen, this.debrief);
  final Json? debrief;
  final List<String> seen;

  @override
  Object? operator [](Object? key) {
    final path = key! as String;
    if (path.endsWith('/debrief')) return debrief;
    if (!path.startsWith('DELETE ')) return null;
    seen.add(path);
    return () => null as http.Response?;
  }
}

abstract class MapBaseReplies implements Map<String, Object> {
  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('The title opens About the book', (tester) async {
    await _read(tester, (read) async {
      await read.contents();
      await read.tour.tapStarting('${read.r.edition.title}, ');
      expect(find.byType(ContentsSheet), findsNothing);
      expect(read.about, isTrue);
    });
  });

  testWidgets('A place opens on the page beside it and offers the way back', (
    tester,
  ) async {
    await _read(tester, (read) async {
      await read.contents('Bookmarks');
      final row = tester.widget<PlaceRow>(find.byType(PlaceRow).first);
      final page = row.entry.page;
      expect(page, isNotNull);
      await read.tour.tapStarting(row.entry.quote.substring(0, 20));
      await read.tour.settle(20);
      expect(find.byType(ContentsSheet), findsNothing);
      expect(read.r.section, 7);
      expect('${read.r.numbered.number}', page);
      expect(find.text('Back to page 1'), findsOneWidget);
      await read.tour.tap('Back to page 1');
      await read.tour.settle(20);
      expect(read.r.numbered.number, 1);
    });
  });

  testWidgets('A highlight opens on the page beside it', (tester) async {
    await _read(tester, (read) async {
      await read.contents('Highlights');
      final row = tester
          .widgetList<PlaceRow>(find.byType(PlaceRow))
          .firstWhere((row) => row.entry.quote == _tide);
      expect(row.entry.page, isNotNull);
      row.entry.open!();
      await read.tour.settle(30);
      expect(read.r.section, 4);
      expect('${read.r.numbered.number}', row.entry.page);
    });
  });

  testWidgets('Undo leaves a highlight, its note and its place untouched', (
    tester,
  ) async {
    await _read(tester, (read) async {
      final before = (await read.stored()).firstWhere((n) => n.quote == _river);
      await read.contents('Highlights');
      await read.hold(_river);
      await read.tour.tap('Delete');
      expect(_rows(tester), isNot(contains(_river)));
      expect(find.text('Highlight deleted'), findsOneWidget);
      await read.tour.tap('Undo');
      expect(_rows(tester), contains(_river));
      await read.tour.settle(80);
      expect(read.deleted, isEmpty);
      final after = (await read.stored()).firstWhere((n) => n.quote == _river);
      expect(
        (after.id, after.body, after.href, after.start, after.end),
        (before.id, before.body, before.href, before.start, before.end),
      );
      expect(after.revision, before.revision);
    });
  });

  testWidgets('A deleted highlight goes once the notice has passed', (
    tester,
  ) async {
    await _read(tester, (read) async {
      await read.contents('Highlights');
      await read.hold(_river);
      await read.tour.tap('Delete');
      expect(read.deleted, isEmpty);
      await read.tour.settle(60);
      expect(find.text('Highlight deleted'), findsNothing);
      expect(read.deleted, hasLength(1));
      expect((await read.stored()).where((n) => n.quote == _river), isEmpty);
    });
  });

  testWidgets('Undo keeps a bookmark, and closing the sheet lets it go', (
    tester,
  ) async {
    await _read(tester, (read) async {
      await read.contents('Bookmarks');
      final quote = tester.widget<PlaceRow>(find.byType(PlaceRow)).entry.quote;
      Future<void> delete() async {
        await read.hold(quote.substring(0, 20));
        await read.tour.tap('Delete');
        expect(find.byType(PlaceRow), findsNothing);
        expect(find.text('Bookmark deleted'), findsOneWidget);
      }

      await delete();
      await read.tour.tap('Undo');
      expect(find.byType(PlaceRow), findsOneWidget);
      expect(read.deleted, isEmpty);
      expect((await read.kept()).single.id, read.marks.id);
      await delete();
      await read.tour.tap('Close');
      expect(read.deleted, ['DELETE bookmarks/${read.marks.id}']);
      expect(await read.kept(), isEmpty);
    });
  });

  testWidgets('A note is edited from its highlight', (tester) async {
    await _read(tester, (read) async {
      await read.contents('Highlights');
      await read.hold(_river);
      await read.tour.tap('Edit note');
      final editor = find.byType(AnnotationEditor);
      expect(editor, findsOneWidget);
      await tester.enterText(
        find
            .descendant(of: editor, matching: find.byType(EditableText))
            .hitTestable()
            .last,
        'He was wrong about the tide.',
      );
      await read.tour.settle(4);
      await read.tour.tap('Save');
      await read.tour.settle(10);
      expect(editor, findsNothing);
      expect(find.textContaining('He was wrong'), findsOneWidget);
      expect(find.byType(ContentsSheet), findsOneWidget);
    });
  });

  testWidgets('Holding the bookmark corner opens the bookmarks', (
    tester,
  ) async {
    await _read(tester, (read) async {
      final finger = await tester.startGesture(const Offset(362, 84));
      await read.tour.settle(8);
      await finger.up();
      await read.tour.settle(10);
      expect(
        tester.widget<ContentsSheet>(find.byType(ContentsSheet)).tab,
        ContentsTab.bookmarks,
      );
      expect(find.byType(PlaceRow), findsOneWidget);
    });
  });

  testWidgets('A long book opens at its chapter, with nested ones indented', (
    tester,
  ) async {
    final novel = SampleNovel.long();
    await _read(tester, (read) async {
      await read.r.load(70, 0);
      await read.tour.settle(20);
      await read.contents();
      final here = find.byWidgetPredicate(
        (row) => row is ChapterRow && row.current,
      );
      expect(here.hitTestable(), findsOneWidget);
      final chapter = tester.getTopLeft(
        find.descendant(of: here, matching: find.byType(Text)).first,
      );
      final list = tester.state<ScrollableState>(
        find.ancestor(of: here, matching: find.byType(Scrollable)).first,
      );
      list.position.jumpTo(list.position.pixels - 13 * 49);
      await read.tour.settle(4);
      final part = tester.getTopLeft(find.text('Part 3: The Sea'));
      expect(chapter.dx, greaterThan(part.dx));
    }, novel: novel);
  });

  testWidgets('The book’s own table of contents comes first', (tester) async {
    await _read(tester, (read) async {
      final middle = read.r.edition.lengthOf('b')! ~/ 2;
      read.r.contents = [
        {'title': 'Part One', 'depth': 0, 'href': 'a', 'offset': 0},
        {'title': 'The far bank', 'depth': 1, 'href': 'b', 'offset': 0},
        {'title': 'The other map', 'depth': 1, 'href': 'b', 'offset': middle},
        {'title': 'Not in this copy', 'depth': 0, 'href': 'z', 'offset': 0},
      ];
      await read.r.load(1, middle + 1);
      await read.tour.settle(20);
      await read.contents();
      final rows = tester.widgetList<ChapterRow>(find.byType(ChapterRow));
      expect(
        [for (final row in rows) (row.title, row.depth, row.current)],
        [
          ('Part One', 0, false),
          ('The far bank', 1, false),
          ('The other map', 1, true),
        ],
      );
      final page = rows.last.value;
      await read.tour.tapStarting('The other map');
      await read.tour.settle(20);
      expect((read.r.section, read.r.offset), (1, middle));
      expect('${read.r.numbered.number}', page);
    });
  });

  testWidgets('Each part ends clear of the sheet, alone and below a notice', (
    tester,
  ) async {
    final novel = SampleNovel.long();
    await _read(
      tester,
      (read) async {
        await read.contents();
        final screen = tester.getRect(find.byType(ReadingPage));
        final sheet = tester.getRect(find.byType(ReadingPanel));
        for (final tab in ContentsTab.values) {
          if (tab != ContentsTab.contents) {
            await read.tour.tap(
              tab == ContentsTab.bookmarks ? 'Bookmarks' : 'Highlights',
            );
          }
          final rows = tab == ContentsTab.contents
              ? find.byType(ChapterRow)
              : find.byType(PlaceRow);
          Future<void> toEnd() async {
            for (var i = 0; i < 4; i++) {
              final list = tester
                  .state<ScrollableState>(
                    find.ancestor(
                      of: rows.first,
                      matching: find.byType(Scrollable),
                    ),
                  )
                  .position;
              list.jumpTo(list.maxScrollExtent);
              await read.tour.settle(3);
            }
          }

          await toEnd();
          final last = tester.getRect(rows.last);
          expect(last.bottom, lessThanOrEqualTo(screen.bottom - 34));
          if (tab == ContentsTab.contents) continue;
          await read.hold(
            tester
                .widget<PlaceRow>(find.byType(PlaceRow).last)
                .entry
                .quote
                .substring(0, 12),
          );
          await read.tour.tap('Delete');
          await read.tour.settle(12);
          await toEnd();
          final notice = tester.getRect(
            find.ancestor(
              of: find.textContaining(' deleted'),
              matching: find.byType(GlassSurface),
            ),
          );
          final end = tester.getRect(find.byType(PlaceRow).last).bottom;
          expect(notice.bottom, lessThan(sheet.bottom - 8 - 16));
          expect(end, lessThan(notice.top));
          await read.tour.tap('Undo');
          await read.tour.settle(12);
        }
      },
      novel: novel,
      many: 14,
    );
  });

  testWidgets('A screen reader hears only the part that shows', (tester) async {
    final handle = tester.ensureSemantics();
    await _read(tester, (read) async {
      final quote = RegExp(RegExp.escape(_tide));
      await read.contents();
      expect(find.semantics.byLabel(quote), findsNothing);
      await read.tour.tap('Highlights');
      expect(find.semantics.byLabel(quote), findsOne);
      expect(find.semantics.byLabel(RegExp('Current chapter')), findsNothing);
    });
    handle.dispose();
  });

  testWidgets('Other news carries out a delete that could still be undone', (
    tester,
  ) async {
    await _read(tester, (read) async {
      await read.contents('Highlights');
      await read.hold(_tide);
      await read.tour.tap('Delete');
      expect(read.deleted, isEmpty);
      toast(tester.element(find.byType(ContentsSheet)), 'Your place changed.');
      await read.tour.settle(20);
      expect(find.text('Undo'), findsNothing);
      expect(read.deleted, hasLength(1));
      expect(_rows(tester), isNot(contains(_tide)));
    });
  });

  group('Look back', () {
    Future<void> press(_Reading read, int row, {int wait = 40}) async {
      final finger = await read.tester.startGesture(
        read.tester.getCenter(find.byType(ChapterRow).at(row)),
      );
      await read.tour.settle(wait);
      await finger.up();
      await read.tour.settle(10);
    }

    testWidgets('A finished chapter is looked back on, and the sheet waits', (
      tester,
    ) async {
      await _read(tester, (read) async {
        read.r.completed.addAll({'a', 'b'});
        await read.contents();
        await press(read, 1);
        expect(find.text('Look back'), findsOne);
        await read.tour.tap('Look back');
        await read.tour.settle(40);
        final looked = tester.widget<Debrief>(find.byType(Debrief)).chapter;
        expect((looked.filed, looked.number), (2, null));
        final sheet = tester.state(
          find.byType(ContentsSheet, skipOffstage: false),
        );
        await tester.binding.handlePopRoute();
        await read.tour.settle(40);
        expect(find.byType(Debrief), findsNothing);
        expect(tester.state(find.byType(ContentsSheet)), sheet);
      });
    });

    testWidgets('A passage in it opens on the page', (tester) async {
      await _read(tester, (read) async {
        read.r.completed.add('b');
        await read.contents();
        await press(read, 1);
        await read.tour.tap('Look back');
        await read.tour.settle(40);
        final quote = SampleNovel()
            .text(SampleNovel().titles[1])
            .split('\n\n')[2]
            .split('. ')
            .first;
        expect(find.textContaining(quote), findsWidgets);
        await read.tour.tap('Read it');
        await read.tour.settle(60);
        expect(find.byType(ContentsSheet), findsNothing);
        expect(read.r.section, 1);
        expect(read.r.text.substring(read.r.offset), startsWith(quote));
      });
    });

    testWidgets('Keep reading goes to the page, where the reader was', (
      tester,
    ) async {
      await _read(tester, (read) async {
        read.r.completed.add('b');
        final (section, offset) = (read.r.section, read.r.offset);
        await read.contents();
        await press(read, 1);
        await read.tour.tap('Look back');
        await read.tour.settle(40);
        await read.tour.tap('Keep reading');
        await read.tour.settle(60);
        expect(find.byType(Debrief), findsNothing);
        expect(find.byType(ContentsSheet), findsNothing);
        expect((read.r.section, read.r.offset), (section, offset));
      });
    });

    testWidgets('Keep reading leaves Listen for the page', (tester) async {
      await _read(tester, (read) async {
        read.r.completed.add('b');
        read.r.listen();
        await read.tour.settle(20);
        await read.contents();
        await press(read, 1);
        await read.tour.tap('Look back');
        await read.tour.settle(40);
        await read.tour.tap('Keep reading');
        await read.tour.settle(60);
        expect(find.byType(ContentsSheet), findsNothing);
        expect(read.r.listening, isFalse);
      });
    });

    testWidgets('An unread chapter never offers it', (tester) async {
      await _read(tester, (read) async {
        read.r.completed.add('a');
        await read.contents();
        await press(read, 2);
        expect(find.text('Read from here'), findsOne);
        expect(find.text('Look back'), findsNothing);
      });
    });

    testWidgets('Nor does one with nothing to show', (tester) async {
      await _read(tester, (read) async {
        read.r.completed.add('b');
        await read.contents();
        await press(read, 1);
        expect(find.text('Read from here'), findsOne);
        expect(find.text('Look back'), findsNothing);
      }, debrief: const {'moments': <Object>[], 'met': <Object>[]});
    });

    testWidgets('A screen reader has it by name', (tester) async {
      final handle = tester.ensureSemantics();
      await _read(tester, (read) async {
        read.r.completed.add('b');
        await read.contents();
        List<String?> named(int row) => [
          for (final id
              in tester
                      .getSemantics(find.byType(ChapterRow).at(row))
                      .getSemanticsData()
                      .customSemanticsActionIds ??
                  const <int>[])
            CustomSemanticsAction.getAction(id)?.label,
        ];
        expect(named(1), ['Read from here', 'Listen from here', 'Look back']);
        expect(named(2), ['Read from here', 'Listen from here']);
      });
      handle.dispose();
    });
  });
}
