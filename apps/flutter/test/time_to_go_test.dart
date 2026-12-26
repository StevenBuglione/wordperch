import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/discovery.dart';
import 'package:wordperch_playground/domain/about_time.dart';
import 'package:wordperch_playground/domain/reading_pace.dart';
import 'package:wordperch_playground/reader/book_overview.dart';
import 'package:wordperch_playground/reader/front/couch/here_time.dart';
import 'package:wordperch_playground/reader/front/home_opening.dart';
import 'package:wordperch_playground/reader/front/reading_length.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';

const _place = {
  'id': '7',
  'title': 'The Harbor',
  'library': 'Books',
  'progressPercent': 40,
  'status': 'reading',
  'chapter': 3,
  'words': 60000,
  'wordsLeft': 7100,
  'chapterWordsLeft': 7100,
};

void main() {
  testWidgets('phone, TV and book page say the same time to go', (
    tester,
  ) async {
    late BuildContext context;
    await tester.pumpWidget(
      Localizations(
        locale: const Locale('en'),
        delegates: const [
          ReaderStringsDelegate(),
          DefaultMaterialLocalizations.delegate,
          DefaultWidgetsLocalizations.delegate,
        ],
        child: Builder(
          builder: (here) {
            context = here;
            return const SizedBox();
          },
        ),
      ),
    );
    await tester.pump();
    final book = CatalogBook.fromJson(_place);
    expect(minutesLeft(context, book), 28);
    expect(
      HomeOpening.standing(context, book, null).join(' '),
      contains('28 minutes to go'),
    );
    expect(HereTime.of(context, book)!.time, '28m');
    expect(HereTime.listening(context, book)!.time, '42m');
  });

  testWidgets('the page of a finished book says when it was finished', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        supportedLocales: const [Locale('en')],
        localizationsDelegates: const [
          ReaderStringsDelegate(),
          DefaultMaterialLocalizations.delegate,
          DefaultWidgetsLocalizations.delegate,
        ],
        home: Material(
          child: BookProgress(
            Details.fromJson({
              'book': {..._place, 'finishedAt': 1798260905, 'status': null},
              'chapters': <Object>[],
            }),
          ),
        ),
      ),
    );
    await tester.pump();
    expect(find.textContaining('Finished '), findsOneWidget);
    expect(find.textContaining('left'), findsNothing);
  });

  test('a place inside a chapter comes to the same time either way', () {
    const pace = ReadingPace();
    final chapters = [
      {'index': 0, 'href': 'a', 'words': 9000, 'length': 50000},
      {'index': 1, 'href': 'b', 'words': 1130, 'length': 6000},
      {'index': 2, 'href': 'c', 'words': 1130, 'length': 6000},
    ];
    for (var offset = 0; offset <= 50000; offset += 500) {
      final words = (9000 * (1 - offset / 50000)).round();
      final left = pace.remaining(chapters, 'a', offset);
      expect(left.chapter, words == 0 ? 1 : pace.minutes(words, null));
      expect(left.book, pace.minutes(words + 2260, null));
    }
    expect(ReadingPace.told(.2), 1);
  });

  test('listening goes at the speed of the voice', () {
    expect(ReadingPace.aloud().minutes(1700, null), 10);
    expect(ReadingPace.aloud(2).minutes(1700, null), 5);
  });

  test('a whole book is told in round numbers', () {
    expect(AboutTime.of(null), isNull);
    expect(AboutTime.of(2)?.minutes, 5);
    expect(AboutTime.of(33)?.minutes, 35);
    expect(AboutTime.of(250)?.hours, 4);
  });
}
