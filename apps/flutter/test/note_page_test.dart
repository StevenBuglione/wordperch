import 'package:flutter/gestures.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/notebook/page_desk.dart';
import 'package:wordperch_playground/data/notebook/page_writer.dart';
import 'package:wordperch_playground/domain/notebook/block.dart';
import 'package:wordperch_playground/domain/notebook/note_page.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/composer/composer.dart';
import 'package:wordperch_playground/reader/notebook/page/picture.dart';
import 'package:wordperch_playground/reader/notebook/page/tools.dart';
import 'package:wordperch_playground/reader/notebook/page/view.dart';
import 'package:wordperch_playground/reader/notebook/stage.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> open(
    WidgetTester tester,
    String id,
    Future<void> Function(PhoneTour tour, PageDesk desk) then, {
    double textScale = 1,
    Map<String, Object> replies = const {},
  }) => PhoneTour.run(tester, screen: const Size(422, 884), replies: replies, (
    tour,
  ) async {
    await tour.visit(['notebook']);
    final doors = tester
        .widget<NotebookStage>(find.byType(NotebookStage))
        .doors;
    tour.start(openNotePage(tour.context, doors, id: id));
    await tour.settle(20);
    await then(tour, doors.session.pages);
  }, textScale: textScale);

  PageWriter writer() => find
      .byType(NotePageView)
      .evaluate()
      .map((element) => (element.widget as NotePageView).writer)
      .last;
  List<PageBlock> blocks() => writer().page!.blocks;

  testWidgets('a long page builds only the lines near the screen', (
    tester,
  ) async {
    await open(tester, 'long', (tour, desk) async {
      expect(find.textContaining('Line 2.'), findsOneWidget);
      expect(find.textContaining('Line 400.'), findsNothing);
    });
  });

  testWidgets('a page opens at the line an answer came from', (tester) async {
    await PhoneTour.run(tester, screen: const Size(422, 884), (tour) async {
      await tour.visit(['notebook']);
      final doors = tester
          .widget<NotebookStage>(find.byType(NotebookStage))
          .doors;
      tour.start(
        openNotePage(tour.context, doors, id: 'long', line: 'long-397'),
      );
      await tour.settle(60);
      final line = find.textContaining('Line 397.', findRichText: true);
      expect(line, findsWidgets);
      expect(tester.getRect(line.first).top, greaterThan(60));
      expect(tester.getRect(line.first).bottom, lessThan(884));
      expect(find.byType(EditableText), findsNothing);
    });
  });

  testWidgets('a link to another book shows both passages and why, once', (
    tester,
  ) async {
    await open(tester, 'hours', (tour, desk) async {
      const why =
          'Mara counts what this chapter measures: how long the water takes to climb.';
      await tester.scrollUntilVisible(
        find.text('Remove'),
        200,
        scrollable: find.byType(Scrollable).last,
      );
      await tour.settle();
      expect(find.text('In another book'), findsOneWidget);
      expect(find.text(why), findsOneWidget);
      expect(
        find.text('In a narrow bay the water has nowhere to go but up.'),
        findsOneWidget,
      );
      await tester.tap(find.text('Open the note'));
      await tour.settle(20);
      expect(writer().id, 'bay');
      await tour.tap('Back');
      await tour.settle(20);
      await tester.tap(find.text('Remove'));
      await tour.settle(20);
      expect(find.text(why), findsNothing);
      expect(writer().page!.pairs, isEmpty);
      await desk.remote.read('hours').then((page) {
        expect(page.pairs, isEmpty);
      });
    });
  });

  testWidgets('a tapped line takes typing and the rest stay', (tester) async {
    await open(tester, 'trust', (tour, desk) async {
      final line = find.textContaining('Low tide comes', findRichText: true);
      await tester.tapAt(tester.getTopLeft(line.first) + const Offset(20, 10));
      await tour.settle();
      expect(find.byType(EditableText), findsOneWidget);
      expect(
        find.textContaining('What the map gets wrong', findRichText: true),
        findsOneWidget,
      );
      final field = tester.widget<EditableText>(find.byType(EditableText));
      expect(field.controller.text, contains('Low tide comes'));
      tester.testTextInput.updateEditingValue(
        TextEditingValue(
          text: '${field.controller.text}!',
          selection: TextSelection.collapsed(
            offset: field.controller.text.length + 1,
          ),
        ),
      );
      await tour.settle();
      expect(blocks()[5].text, 'Low tide comes an hour later than it says!');
      await tour.tap('Undo');
      await tour.settle();
      expect(blocks()[5].text, 'Low tide comes an hour later than it says');
    });
  });

  testWidgets('a held line moves where it is dropped', (tester) async {
    await open(tester, 'trust', (tour, desk) async {
      final before = [for (final block in blocks()) block.id];
      final from = tester.getCenter(
        find.textContaining('The bridge isn’t', findRichText: true).first,
      );
      final to = tester.getCenter(
        find.textContaining('Low tide comes', findRichText: true).first,
      );
      final finger = await tester.startGesture(from);
      await tester.pump(kLongPressTimeout + const Duration(milliseconds: 80));
      for (var i = 1; i <= 10; i++) {
        await finger.moveTo(Offset.lerp(from, to, i / 10)!);
        await tester.pump(const Duration(milliseconds: 16));
      }
      await tour.settle(4);
      await finger.up();
      await tour.settle();
      final after = [for (final block in blocks()) block.id];
      expect(after, isNot(before));
      expect(after.indexOf(before[3]), 5);
    });
  });

  for (final scale in [1.0, 1.35, 2.0]) {
    testWidgets('a line that just fits stays clear of its handle at $scale', (
      tester,
    ) async {
      await open(tester, 'trust', textScale: scale, (tour, desk) async {
        Finder line(String words) =>
            find.textContaining(words, findRichText: true);
        Map<String, double> tops() => {
          for (final words in [
            'Mara traced',
            'What the map gets',
            'The bridge',
            'Low tide',
          ])
            if (line(words).evaluate().isNotEmpty)
              words: tester.getTopLeft(line(words).first).dy,
        };
        final before = tops();
        expect(before, isNotEmpty);
        await tester.tapAt(
          tester.getTopLeft(line('The map is the only').first) +
              const Offset(20, 10),
        );
        await tour.settle();
        expect(tops(), before);
        final bars = find.byWidgetPredicate(
          (widget) => widget is CustomPaint && widget.size == const Size(17, 8),
        );
        final field = find.byType(EditableText);
        final first = tester.widget<EditableText>(field).controller.text;
        final start = first.substring(
          0,
          first.length - blocks().first.text.length,
        );
        var closest = double.infinity;
        for (var more = 1; more < 110; more++) {
          final typed = '$start${'l' * more}';
          await tester.enterText(field, typed);
          await tour.settle(2);
          final pen = tester.state<EditableTextState>(field).renderEditable;
          for (final box in pen.getBoxesForSelection(
            TextSelection(baseOffset: start.length, extentOffset: typed.length),
          )) {
            final end = pen.localToGlobal(Offset(box.right, box.top)).dx;
            final room = tester.getRect(bars).left - end;
            closest = room < closest ? room : closest;
          }
        }
        expect(blocks().first.text, 'l' * 109);
        expect(closest, greaterThanOrEqualTo(6));
        expect(closest, lessThan(20));
      });
    });
  }

  testWidgets('choosing a line never changes how it wraps', (tester) async {
    await open(tester, 'trust', (tour, desk) async {
      double tall() => tester
          .getSize(
            find
                .textContaining('The map is the only', findRichText: true)
                .first,
          )
          .height;
      final still = tall();
      await tester.tapAt(
        tester.getTopLeft(
              find
                  .textContaining('The map is the only', findRichText: true)
                  .first,
            ) +
            const Offset(30, 10),
      );
      await tour.settle();
      expect(tester.getSize(find.byType(EditableText)).height, still);
    });
  });

  testWidgets('the line being typed stays above the keyboard', (tester) async {
    await open(tester, 'long', (tour, desk) async {
      final lines = find.textContaining('Line 5.', findRichText: true);
      final place = tester.getCenter(lines.first);
      await tester.tapAt(place);
      tester.view.viewInsets = const FakeViewPadding(bottom: 336);
      await tour.settle(20);
      final field = tester.getRect(find.byType(EditableText));
      final tools = tester.getRect(find.byType(PageTools));
      expect(tools.bottom, lessThanOrEqualTo(884 - 336));
      expect(field.bottom, lessThan(tools.top));
      expect(field.top, greaterThan(59 + 44));
    });
  });

  testWidgets('a notice stays off the line being typed', (tester) async {
    await open(tester, 'long', (tour, desk) async {
      final lines = find.textContaining('Line 5.', findRichText: true);
      await tester.tapAt(tester.getCenter(lines.first));
      tester.view.viewInsets = const FakeViewPadding(bottom: 336);
      await tour.settle(20);
      toast(tester.element(find.byType(PageTools)), 'Your place changed.');
      await tour.settle(20);
      final notice = tester.getRect(find.text('Your place changed.'));
      final field = tester.getRect(find.byType(EditableText));
      expect(notice.overlaps(field), isFalse);
      expect(
        notice.bottom,
        lessThan(tester.getRect(find.byType(PageTools)).top),
      );
      expect(notice.top, greaterThan(59 + 44));
    });
  });

  testWidgets('a new page left empty is never kept', (tester) async {
    await PhoneTour.run(tester, screen: const Size(422, 884), (tour) async {
      await tour.visit(['notebook']);
      final desk = tester
          .widget<NotebookStage>(find.byType(NotebookStage))
          .doors
          .session
          .pages;
      final before = (await desk.home()).recent.length;
      await tour.tap('New page');
      await tour.settle(20);
      expect(find.byType(NotePageView), findsOneWidget);
      tester.state<NavigatorState>(find.byType(Navigator).first).pop();
      await tour.settle(20);
      expect((await desk.home()).recent.length, before);
    });
  });

  testWidgets('search finds words on pages and in older highlights', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: const Size(422, 884), (tour) async {
      await tour.visit(['notebook']);
      await tour.tap('Search your notebook');
      await tour.settle();
      await tester.enterText(find.byType(EditableText), 'wider');
      await tour.settle(20);
      expect(find.text('Why Mara trusts the map'), findsOneWidget);
      await tester.enterText(find.byType(EditableText), 'glasshouse');
      await tour.settle(20);
      expect(find.text('Highlights and notes'), findsOneWidget);
    });
  });

  testWidgets('a line moves, links and goes without dragging', (tester) async {
    await open(tester, 'trust', (tour, desk) async {
      Future<void> grip(String line) async {
        await tester.tapAt(
          tester.getTopLeft(
                find.textContaining(line, findRichText: true).first,
              ) +
              const Offset(20, 10),
        );
        await tour.settle();
        await tour.tap('Move or change this line');
      }

      final moved = blocks()[5].id;
      await grip('Low tide comes');
      await tour.tap('Move up');
      expect(blocks()[4].id, moved);
      await tour.tap('Move or change this line');
      await tour.tap('Link to a page');
      await tour.settle(20);
      await tour.tap('The ferryman');
      await tour.settle(20);
      expect(blocks()[5].linked, 'keeper');
      await tour.tap('Undo');
      await tour.settle();
      expect(blocks()[5].linked, isNull);
      await grip('Low tide comes');
      await tour.tap('Delete line');
      expect(blocks().any((block) => block.id == moved), isFalse);
      await tour.tap('Undo');
      await tour.settle();
      expect(blocks()[4].id, moved);
    });
  });

  testWidgets('the reader says who or what a page is about', (tester) async {
    await open(tester, 'trust', (tour, desk) async {
      final before = writer().page!.card.kind;
      expect(before, isNot(PageKind.person));
      await tour.tap('More');
      await tour.tap('What it’s about');
      await tour.tap('Person');
      expect(writer().page!.card.kind, PageKind.person);
      await tour.settle(40);
      final kept = await desk.remote.read('trust');
      expect(kept.card.kind, PageKind.person);
      await tour.tap('Undo');
      await tour.settle(40);
      expect(writer().page!.card.kind, before);
    });
  });

  testWidgets(
    'a server from before doesn’t offer to change what a page is about',
    (tester) async {
      await open(
        tester,
        'older',
        (tour, desk) async {
          expect(writer().page!.card.kind, PageKind.idea);
          expect(find.textContaining('Trust is kept'), findsOneWidget);
          expect(find.text('In another book'), findsNothing);
          await tour.tap('More');
          expect(find.text('Delete page'), findsOneWidget);
          expect(find.text('What it’s about'), findsNothing);
        },
        replies: const {
          'GET me/notebook/pages/older': {
            'page': {
              'id': 'older',
              'title': 'Trust',
              'kind': 'idea',
              'layout': 'plain',
              'author': 'agent',
              'revision': 3,
              'preview': 'Trust is kept',
              'createdAt': 1,
              'updatedAt': 2,
            },
            'blocks': [
              {
                'id': 'older-1',
                'kind': 'paragraph',
                'text': 'Trust is kept in small things.',
                'author': 'agent',
                'revision': 1,
              },
            ],
            'links': <Object>[],
            'linkedFrom': <Object>[],
          },
        },
      );
    },
  );

  Future<void> toPicture(WidgetTester tester, PhoneTour tour) async {
    await tester.scrollUntilVisible(
      find.byType(PagePicture),
      200,
      scrollable: find
          .descendant(
            of: find.byType(NotePageView).last,
            matching: find.byType(Scrollable),
          )
          .first,
    );
    await tour.settle();
    await Scrollable.ensureVisible(
      tester.element(find.byType(PagePicture)),
      alignment: .3,
    );
    await tour.settle();
  }

  testWidgets('a picture says what it rests on, and that opens the book', (
    tester,
  ) async {
    await open(tester, 'trust', (tour, desk) async {
      await toPicture(tester, tour);
      final source = find.bySemanticsLabel('Chapter 1. Open in the book');
      expect(source, findsOneWidget);
      await tester.ensureVisible(source.last);
      await tour.settle();
      await tester.tap(source.last);
      await tour.settle(40);
      expect(find.byType(ReadingPage), findsOneWidget);
    });
  });

  testWidgets('a kept picture goes with a question about it', (tester) async {
    await open(tester, 'trust', (tour, desk) async {
      await toPicture(tester, tour);
      final page = writer().page!.card.id;
      final drawn = blocks().firstWhere((b) => b.kind == LineKind.picture);
      await tester.tap(find.byType(PagePicture));
      await tour.settle(20);
      await tour.tap('Ask about this');
      await tour.settle(40);
      expect(find.text('What holds her to the map'), findsOneWidget);
      final chat = tester.widget<Composer>(find.byType(Composer).last).desk;
      final sent = chat.attachments.single;
      expect(sent.context!['locator'], '$page/${drawn.id}');
      expect(sent.context!['label'], 'Picture on “Why Mara trusts the map”');
      expect(sent.context!['book'], 'test');
      expect(sent.body, contains('The ferryman doubts it.'));
      expect(sent.body, contains('Out of date'));
      expect(sent.body, contains('counting the hours'));
      expect(chat.chat.book?.id, 'test');
      await tour.tap('Back');
      await tour.settle(20);
      final view = tester.widget<NotePageView>(find.byType(NotePageView).last);
      expect(view.doors.live!.active, isFalse);
      expect(writer().page!.card.id, page);
      expect(find.byType(PagePicture), findsOneWidget);
    });
  });

  testWidgets('a picture opens large, and its words can change', (
    tester,
  ) async {
    await open(tester, 'trust', (tour, desk) async {
      await tester.scrollUntilVisible(
        find.byType(PagePicture),
        200,
        scrollable: find
            .descendant(
              of: find.byType(NotePageView).last,
              matching: find.byType(Scrollable),
            )
            .first,
      );
      await tour.settle();
      await tester.tapAt(
        tester.getTopLeft(find.byType(PagePicture)) + const Offset(60, 20),
      );
      await tour.settle(20);
      await tour.tap('Change the words');
      await tour.settle(20);
      final name = find.byWidgetPredicate(
        (widget) =>
            widget is EditableText && widget.controller.text == 'Out of date',
      );
      expect(name, findsOneWidget);
      await tester.enterText(name, 'Older than the bridge');
      await tour.tap('Done');
      await tour.settle(20);
      expect(
        '${blocks().firstWhere((b) => b.kind == LineKind.picture).fields}',
        contains('Older than the bridge'),
      );
    });
  });

  testWidgets('one tap on Back leaves while typing and keeps the words', (
    tester,
  ) async {
    await open(tester, 'trust', (tour, desk) async {
      await tester.tapAt(
        tester.getTopLeft(
              find.textContaining('Low tide comes', findRichText: true).first,
            ) +
            const Offset(20, 10),
      );
      await tour.settle();
      final field = find.byType(EditableText);
      await tester.enterText(field, 'Low tide comes late');
      await tour.tap('Back');
      await tour.settle(20);
      expect(find.byType(NotePageView), findsNothing);
      expect(desk.unsent, isFalse);
      expect(
        (await desk.remote.read('trust')).blocks.map((block) => block.text),
        contains('Low tide comes late'),
      );
    });
  });

  testWidgets('a deleted page comes back from the message that follows', (
    tester,
  ) async {
    await open(tester, 'trust', (tour, desk) async {
      await tour.tap('More');
      await tour.settle(10);
      await tour.tap('Delete page');
      await tour.settle(20);
      expect(tester.takeException(), isNull);
      expect(find.byType(NotePageView), findsNothing);
      await expectLater(desk.remote.read('trust'), throwsA(anything));
      await tour.tap('Undo');
      await tour.settle(20);
      expect((await desk.remote.read('trust')).blocks, isNotEmpty);
    });
  });
}
