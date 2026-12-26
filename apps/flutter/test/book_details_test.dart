import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/details.dart';
import 'package:wordperch_playground/reader/front/seated_cover.dart';

import 'support/phone_tour.dart';

const _phone = Size(402, 874);
const _iphone = TargetPlatformVariant({TargetPlatform.iOS});

Json _long(Json whole, {required int reading}) => {
  ...whole,
  'book': {
    ...whole['book'] as Json,
    'chapter': reading,
    'chapters': 200,
    'progressPercent': reading ~/ 2,
  },
  'sections': [
    for (var i = 0; i < 200; i++)
      {
        'href': 'c$i',
        'chapter': i + 1,
        'index': i,
        'title': 'Chapter ${i + 1}',
        'length': 100,
        'words': 2000,
        'completed': i + 1 < reading,
      },
  ],
};

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets(
    'two hundred chapters scroll with the page from the one being read',
    (tester) async {
      final replies = <String, Object>{};
      await PhoneTour.run(
        tester,
        (tour) async {
          final cover = find.byType(SeatedCover).hitTestable().first;
          final book = tester.widget<SeatedCover>(cover).book.id;
          final whole = await tester.runAsync(
            () => tour.api.get(Operation.readerBookDetail, path: {'id': book}),
          );
          replies['books/$book/detail'] = _long(
            jsonDecode(jsonEncode(whole)) as Json,
            reading: 120,
          );
          await tester.tap(cover);
          await tour.settle();
          final page = find.byType(BookDetails);
          final columns = find.descendant(
            of: page,
            matching: find.byWidgetPredicate(
              (widget) => widget is Scrollable && widget.axis == Axis.vertical,
            ),
          );
          expect(columns, findsOneWidget);
          expect(tester.getRect(columns), Offset.zero & _phone);
          final position = tester.state<ScrollableState>(columns).position;
          position.jumpTo(200);
          await tour.settle(2);
          expect(tour.labels, containsAll(['Chapter 120', 'Chapter 121']));
          expect(tour.labels, isNot(contains('Chapter 119')));
          expect(tour.labels, isNot(contains('Chapter 170')));

          while (position.pixels < position.maxScrollExtent) {
            position.jumpTo(
              (position.pixels + 600).clamp(0, position.maxScrollExtent),
            );
            await tour.settle(1);
          }
          expect(
            tester.getBottomLeft(find.text('Chapter 200')).dy,
            lessThan(_phone.height - 152),
          );

          position.jumpTo(0);
          await tour.settle(2);
          await tour.tap('119 earlier chapters');
          expect(tour.labels, containsAll(['Chapter 1', 'Chapter 2']));
          expect(tour.labels, isNot(contains('119 earlier chapters')));
        },
        screen: _phone,
        replies: replies,
      );
    },
    variant: _iphone,
  );

  testWidgets(
    'a book opens before its chapters are ready, then fills them in',
    (tester) async {
      final replies = <String, Object>{};
      await PhoneTour.run(
        tester,
        (tour) async {
          final cover = find.byType(SeatedCover).hitTestable().first;
          final book = tester.widget<SeatedCover>(cover).book.id;
          final path = 'books/$book/detail';
          final whole = await tester.runAsync(
            () => tour.api.get(Operation.readerBookDetail, path: {'id': book}),
          );
          replies[path] = {
            ...jsonDecode(jsonEncode(whole)) as Json,
            'sections': <Json>[],
          };
          await tester.tap(cover);
          await tester.pump();
          for (var i = 0; i < 20; i++) {
            await tester.pump(const Duration(milliseconds: 100));
          }
          expect(find.byType(BookDetails), findsOneWidget);
          expect(tour.labels, contains('Chapters'));
          expect(tour.labels, isNot(contains('The map room')));
          expect(find.byType(CircularProgressIndicator), findsOneWidget);

          replies.remove(path);
          await tester.pump(const Duration(seconds: 3));
          await tour.settle();
          expect(tour.labels, contains('The map room'));
          expect(find.byType(CircularProgressIndicator), findsNothing);
        },
        screen: _phone,
        replies: replies,
      );
    },
    variant: _iphone,
  );

  testWidgets('a book that never gets chapters says so', (tester) async {
    final replies = <String, Object>{};
    await PhoneTour.run(
      tester,
      (tour) async {
        final cover = find.byType(SeatedCover).hitTestable().first;
        final book = tester.widget<SeatedCover>(cover).book.id;
        final whole = await tester.runAsync(
          () => tour.api.get(Operation.readerBookDetail, path: {'id': book}),
        );
        replies['books/$book/detail'] = {
          ...jsonDecode(jsonEncode(whole)) as Json,
          'sections': <Json>[],
        };
        await tester.tap(cover);
        for (var i = 0; i < 150; i++) {
          await tester.pump(const Duration(seconds: 1));
        }
        expect(find.byType(BookDetails), findsOneWidget);
        expect(find.byType(CircularProgressIndicator), findsNothing);
      },
      screen: _phone,
      replies: replies,
    );
  }, variant: _iphone);
}
