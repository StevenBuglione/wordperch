import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/details.dart';

import 'support/phone_tour.dart';

const _phone = Size(402, 874);
const _iphone = TargetPlatformVariant({TargetPlatform.iOS});

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets(
    'a book opens before its chapters are ready, then fills them in',
    (tester) async {
      final replies = <String, Object>{};
      await PhoneTour.run(
        tester,
        (tour) async {
          final cover = find.byType(BookCover).hitTestable().first;
          final book = tester.widget<BookCover>(cover).book.id;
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
          expect(tour.labels, isNot(contains('Chapter 2')));
          expect(find.byType(CircularProgressIndicator), findsOneWidget);

          replies.remove(path);
          await tester.pump(const Duration(seconds: 3));
          await tour.settle();
          expect(tour.labels, contains('Chapter 2'));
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
        final cover = find.byType(BookCover).hitTestable().first;
        final book = tester.widget<BookCover>(cover).book.id;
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
