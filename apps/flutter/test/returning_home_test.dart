import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/domain/returning.dart';
import 'package:wordperch_playground/reader/live/talk.dart' show TalkReason;
import 'package:wordperch_playground/reader/reading_spot.dart';
import 'package:wordperch_playground/reader/returning/home_card.dart';

import 'support/phone_tour.dart';

HomeReturn _after(int days, {bool again = false, String? sentence}) =>
    HomeReturn(
      stopped: (href: 'h', offset: 40, chapter: 23),
      lastRead: DateTime.now().subtract(Duration(days: days)),
      read: const Duration(hours: 3),
      again: again,
      sentence: sentence,
    );

void main() {
  setUpAll(PhoneTour.loadFonts);

  test('the card waits three weeks and never comes for a book read before', () {
    final now = DateTime.now();
    expect(_after(20).showsAt(now), isFalse);
    expect(_after(22).showsAt(now), isTrue);
    expect(_after(60, again: true).showsAt(now), isFalse);
  });

  Future<void> card(
    WidgetTester tester,
    HomeReturn returning,
    Future<void> Function(PhoneTour tour, List<TalkReason> said, List<int> read)
    body, {
    List<String>? purposes,
  }) => PhoneTour.run(
    tester,
    screen: const Size(402, 874),
    replies: {
      if (purposes != null)
        'me/voice': {
          'account': 'Simulated',
          'available': true,
          'purposes': purposes,
        },
    },
    (tour) async {
      final said = <TalkReason>[], read = <int>[];
      await tour.show(
        Center(
          child: ReturnCard(
            tour.session,
            tour.book,
            returning,
            read: () => read.add(1),
            talk: said.add,
          ),
        ),
      );
      await tour.settle(20);
      await body(tour, said, read);
    },
  );

  testWidgets('it says where and when, and each part does its own thing', (
    tester,
  ) async {
    await card(tester, _after(43), (tour, said, read) async {
      expect(find.text('You stopped in Chapter 23'), findsOneWidget);
      expect(find.text('Six weeks ago'), findsOneWidget);
      await tester.tap(find.text('Six weeks ago'));
      expect(read, hasLength(1));
      await tester.tap(find.text('Talk me back in'));
      expect(said.single.purpose.wire, 'catchUp');
      expect(said.single.place, (href: 'h', offset: 40));
      await tester.longPress(find.text('You stopped in Chapter 23'));
      await tour.settle(20);
      await tester.tap(find.text('Let me try first'));
      await tour.settle(20);
      expect(said.last.purpose.wire, 'remember');
    });
  });

  testWidgets('without a voice that can recap there is nothing to start', (
    tester,
  ) async {
    await card(tester, purposes: [], _after(43), (tour, said, read) async {
      expect(find.text('You stopped in Chapter 23'), findsOneWidget);
      expect(find.text('Talk me back in'), findsNothing);
      await tester.longPress(find.text('You stopped in Chapter 23'));
      await tour.settle(20);
      expect(find.text('Let me try first'), findsNothing);
      expect(said, isEmpty);
    });
  });

  testWidgets('a voice that only recaps doesn’t offer to listen first', (
    tester,
  ) async {
    await card(tester, purposes: ['catchUp'], _after(43), (
      tour,
      said,
      read,
    ) async {
      await tester.longPress(find.text('Talk me back in'));
      await tour.settle(20);
      expect(find.text('Let me try first'), findsNothing);
      await tester.tap(find.text('Talk me back in'));
      expect(said.last.purpose.wire, 'catchUp');
    });
  });

  testWidgets('a sentence already written stands alone', (tester) async {
    await card(tester, _after(43, sentence: 'Mara has the second map.'), (
      tour,
      said,
      read,
    ) async {
      expect(find.text('Mara has the second map.'), findsOneWidget);
      expect(find.text('Six weeks ago'), findsNothing);
    });
  });

  testWidgets('it goes away once the reader has read on', (tester) async {
    await card(tester, _after(43), (tour, said, read) async {
      final session = tester
          .widget<ReturnCard>(find.byType(ReturnCard))
          .session;
      ReadingSpot at(int offset) => ReadingSpot(
        tester.widget<ReturnCard>(find.byType(ReturnCard)).book,
        ReadingWay.page,
        23,
        50,
        left: (href: 'h', offset: offset),
      );
      session.readingSpot.value = at(40);
      await tour.settle(5);
      expect(find.text('Six weeks ago'), findsOneWidget);
      session.readingSpot.value = at(900);
      await tour.settle(5);
      expect(find.text('Six weeks ago'), findsNothing);
    });
  });
}
