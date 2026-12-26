import 'dart:convert';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show MaterialApp;
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/front/seated_cover.dart';
import 'package:wordperch_playground/reader/reading_spot.dart';
import 'package:wordperch_playground/reader/resume_strip.dart';
import 'package:wordperch_playground/ui/named_line.dart';

import 'support/phone_tour.dart';

const _phone = Size(402, 874);
const _shouted =
    'CHAPTER XIII. MUTUAL AFFINITIES OF ORGANIC BEINGS: MORPHOLOGY: '
    'EMBRYOLOGY: RUDIMENTARY ORGANS.';
const _long =
    'In which the keeper of the northern lamp refuses for a third time to '
    'leave the rock, and is visited by his sister, her dog and the harbour '
    'master';

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> about(
    WidgetTester tester,
    String title,
    void Function(PhoneTour tour) expects,
  ) async {
    final replies = <String, Object>{};
    await PhoneTour.run(
      tester,
      (tour) async {
        final cover = find.byType(SeatedCover).hitTestable().first;
        final id = tester.widget<SeatedCover>(cover).book.id;
        final whole = await tester.runAsync(
          () => tour.api.get(Operation.readerBookDetail, path: {'id': id}),
        );
        final detail = jsonDecode(jsonEncode(whole)) as Json;
        replies['books/$id/detail'] = {
          ...detail,
          'book': {
            ...detail['book'] as Json,
            'chapter': 15,
            'chapterTitle': title,
            'progressPercent': 79,
          },
        };
        await tester.tap(cover);
        await tour.settle();
        expects(tour);
      },
      screen: _phone,
      replies: replies,
    );
  }

  testWidgets('A book’s page says the printed number and its share', (
    tester,
  ) async {
    await about(tester, _shouted, (tour) {
      final line = tour.labels.singleWhere((said) => said.contains('79%'));
      expect(line, startsWith('Chapter 13  ·  79%'));
      expect(line, isNot(contains('AFFINITIES')));
    });
  });

  testWidgets('Without a number the name keeps to two lines and whole words', (
    tester,
  ) async {
    await about(tester, _long, (tour) {
      final line = tour.labels.singleWhere((said) => said.contains('79%'));
      final name = line.split('…').first;
      expect(line, contains('…  ·  79%'));
      expect(_long, startsWith('$name '));
      final drawn = tester.getSize(find.text(line)).height;
      expect(drawn, lessThan(3 * 17 * 1.2));
    });
  });

  testWidgets('The small bar says only the printed number', (tester) async {
    await PhoneTour.run(tester, screen: _phone, (tour) async {
      final book = await tour.session.catalog.book('test');
      tour.session.rememberReading(
        ReadingSpot(
          book,
          ReadingWay.page,
          15,
          79,
          here: true,
          chapterTitle: _shouted,
        ),
      );
      await tour.settle(20);
      final strip = find.byType(ResumeStrip);
      Finder said(String words) =>
          find.descendant(of: strip, matching: find.text(words));
      expect(said('Chapter 13'), findsOneWidget);
      expect(said(' · 79%'), findsOneWidget);
    });
  });

  testWidgets('A name that fits is left alone and one long word stays', (
    tester,
  ) async {
    late BuildContext context;
    await tester.pumpWidget(
      MaterialApp(
        home: Builder(
          builder: (inner) {
            context = inner;
            return const SizedBox();
          },
        ),
      ),
    );
    String cut(String name, {double room = 200, int lines = 2}) =>
        nameWithin(context, name, 17, room: room, lines: lines);
    expect(cut('The Tern'), 'The Tern');
    expect(cut('Unforeseeable' * 9), 'Unforeseeable' * 9);
    final one = cut(_long, lines: 1), two = cut(_long);
    expect(one, endsWith('…'));
    expect(one.length, lessThan(two.length));
    expect(_long, startsWith('${one.substring(0, one.length - 1)} '));
  });
}
