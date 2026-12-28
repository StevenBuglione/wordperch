import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/chats/arriving.dart';
import 'package:wordperch_playground/reader/chats/group.dart';
import 'package:wordperch_playground/reader/chats/line.dart';
import 'package:wordperch_playground/reader/chats/room_page.dart';
import 'package:wordperch_playground/reader/chats/rooms.dart';
import 'package:wordperch_playground/reader/chats/stage.dart';
import 'package:wordperch_playground/reader/composer/composer.dart';
import 'package:wordperch_playground/studio/chat_preview/server.dart';

import 'support/phone_tour.dart';

const phone = Size(402, 874);

ChatStage stage(PhoneTour tour) =>
    tour.tester.widget<ChatStage>(find.byType(ChatStage));

Finder groupOf(String words) => find.ancestor(
  of: find.text(words, skipOffstage: false),
  matching: find.byType(ChatGroupView, skipOffstage: false),
);

int linesIn(Finder group) => find
    .descendant(
      of: group,
      matching: find.byType(ChatLine, skipOffstage: false),
      skipOffstage: false,
    )
    .evaluate()
    .length;

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('the Chats tab opens the composer', (tester) async {
    await PhoneTour.run(tester, screen: phone, (tour) async {
      await tour.tap('Chats');
      expect(stage(tour).history, isFalse);
      expect(find.byType(Composer).hitTestable(), findsOneWidget);
    });
  });

  testWidgets('the Chats tab leaves the list and a book’s page', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: phone, (tour) async {
      await tour.tap('Chats');
      final rooms = stage(tour).rooms;
      rooms.desk
        ..fresh()
        ..write('Who drew the second map?');
      for (final leave in [
        () => tour.tap('Chats'),
        () async {
          await tour.tap('Home');
          await tour.tap('Chats');
        },
      ]) {
        for (final room in [null, const BookRoom('test', 'A World of Tides')]) {
          stage(tour).toggleHistory(true);
          await tour.settle();
          if (room != null) {
            tester.state<ChatStageState>(find.byType(ChatStage)).enter(room);
            await tour.settle();
            rooms.desk.writing.value = false;
            await tour.settle();
          }
          await leave();
          expect(stage(tour).history, isFalse);
          expect(rooms.room, isNull);
          expect(rooms.desk.writing.value, isTrue);
          expect(rooms.desk.draft.text, 'Who drew the second map?');
        }
      }
      await tour.tap('Show tabs');
      await tour.tap('Chats');
      expect(stage(tour).history, isFalse);
      expect(rooms.desk.writing.value, isTrue);
      expect(rooms.desk.draft.text, 'Who drew the second map?');
    });
  });

  testWidgets('a link to the list still opens the list', (tester) async {
    await PhoneTour.run(tester, screen: phone, (tour) async {
      await tour.visit(const ['chats']);
      expect(stage(tour).history, isTrue);
      expect(find.text('A World of Tides').hitTestable(), findsWidgets);
    });
  });

  testWidgets('an open chat stays where it was', (tester) async {
    await PhoneTour.run(tester, screen: phone, (tour) async {
      await tour.tap('Chats');
      final rooms = stage(tour).rooms;
      unawaited(rooms.desk.open('estuary'));
      await tour.settle();
      if (find.text('Home').hitTestable().evaluate().isEmpty) {
        await tour.tap('Show tabs');
      }
      await tour.tap('Home');
      await tour.tap('Chats');
      expect(stage(tour).history, isFalse);
      expect(rooms.desk.chat.thread?['id'], 'estuary');
    });
  });

  testWidgets('one busy book leaves room for the other chats', (tester) async {
    await PhoneTour.run(
      tester,
      screen: phone,
      chats: ChatPreviewState()..history = SampleHistory.heavy,
      (tour) async {
        await tour.visit(const ['chats']);
        final busy = groupOf('44 more'), loose = groupOf('Not about a book');
        expect(linesIn(busy), 3);
        expect(linesIn(loose), 4);
        expect(tester.getSize(busy).height, lessThan(300));
        expect(tester.getTopLeft(loose).dy, lessThan(phone.height * .55));
        tester.widget<ChatGroupView>(loose).spreadOut();
        await tour.settle();
        expect(linesIn(groupOf('Not about a book')), 17);
        expect(find.text('13 more'), findsNothing);
        expect(tester.takeException(), isNull);
      },
    );
  });

  testWidgets(
    'a newest chat without a book keeps the busy book’s large cover',
    (tester) async {
      await PhoneTour.run(
        tester,
        screen: phone,
        chats: ChatPreviewState()..history = SampleHistory.heavyLoose,
        (tour) async {
          await tour.visit(const ['chats']);
          final loose = groupOf('Not about a book'), busy = groupOf('44 more');
          expect(tester.widget<ChatGroupView>(loose).first, isTrue);
          expect(tester.widget<ChatGroupView>(busy).first, isTrue);
          expect(
            tester.getTopLeft(loose).dy,
            lessThan(tester.getTopLeft(busy).dy),
          );
        },
      );
    },
  );

  testWidgets('large text fits every kind of chat', (tester) async {
    await PhoneTour.run(
      tester,
      screen: const Size(360, 800),
      textScale: 2,
      chats: ChatPreviewState()..history = SampleHistory.heavyBare,
      (tour) async {
        await tour.visit(const ['chats']);
        expect(
          find.text('Not about a book', skipOffstage: false),
          findsWidgets,
        );
        expect(tester.takeException(), isNull);
      },
    );
  });

  testWidgets('a large screen opens the chats of a phone', (tester) async {
    await PhoneTour.run(tester, screen: const Size(1366, 1024), (tour) async {
      await tour.tap('Chats');
      expect(find.byType(ChatStage), findsOneWidget);
      expect(tester.takeException(), isNull);
    });
  });

  for (final window in const [Size(1194, 834), Size(834, 1194)]) {
    testWidgets('a book’s chat is not left for the newest one, $window', (
      tester,
    ) async {
      await PhoneTour.run(tester, screen: window, (tour) async {
        await tour.visit(const ['ask', 'test']);
        final desk = stage(tour).rooms.desk;
        expect(desk.chat.thread, isNull);
        expect(desk.book?.id, 'test');
      });
    });
  }

  testWidgets('Chats beside its list opens the newest chat', (tester) async {
    await PhoneTour.run(tester, screen: const Size(1194, 834), (tour) async {
      await tour.visit(const ['ask']);
      expect(stage(tour).rooms.desk.chat.thread, isNotNull);
    });
  });

  for (final asked in const ['Recap', 'Who’s who', 'Quiz']) {
    testWidgets('$asked on a book’s page beside the list shows its answer', (
      tester,
    ) async {
      await PhoneTour.run(tester, screen: const Size(1194, 834), (tour) async {
        await tour.tap('Chats');
        await tour.tap('A World of Tides');
        expect(find.byType(RoomPage), findsOneWidget);
        await tour.tap(asked);
        expect(stage(tour).rooms.room, isNull);
        expect(find.byType(RoomPage), findsNothing);
        expect(find.byType(ChatArrival), findsOneWidget);
        final desk = stage(tour).rooms.desk;
        expect(desk.chat.busy || desk.chat.thread != null, isTrue);
        expect(desk.book?.title, 'A World of Tides');
      });
    });
  }
}
