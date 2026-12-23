import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/chats/group.dart';
import 'package:wordperch_playground/reader/chats/line.dart';
import 'package:wordperch_playground/reader/chats/stage.dart';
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

  testWidgets('the Chats tab opens the list', (tester) async {
    await PhoneTour.run(tester, screen: phone, (tour) async {
      await tour.tap('Chats');
      expect(stage(tour).history, isTrue);
      expect(find.text('A World of Tides').hitTestable(), findsWidgets);
    });
  });

  testWidgets('an empty new chat gives way to the list', (tester) async {
    await PhoneTour.run(tester, screen: phone, (tour) async {
      await tour.tap('Chats');
      stage(tour).rooms.write();
      stage(tour).toggleHistory(false);
      await tour.settle();
      expect(stage(tour).history, isFalse);
      stage(tour).rooms.desk.writing.value = false;
      await tour.settle();
      await tour.tap('Home');
      await tour.tap('Chats');
      expect(stage(tour).history, isTrue);
    });
  });

  testWidgets('unsent words and an open chat stay where they were', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: phone, (tour) async {
      await tour.tap('Chats');
      final rooms = stage(tour).rooms;
      stage(tour).toggleHistory(false);
      rooms.desk
        ..fresh()
        ..write('Who drew the second map?');
      await tour.settle();
      await tour.tap('Show tabs');
      await tour.tap('Home');
      await tour.tap('Chats');
      expect(stage(tour).history, isFalse);
      expect(rooms.desk.draft.text, 'Who drew the second map?');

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
        await tour.tap('Chats');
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
          await tour.tap('Chats');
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

  testWidgets('a large screen still opens on the question', (tester) async {
    await PhoneTour.run(tester, screen: const Size(1366, 1024), (tour) async {
      await tour.tap('Chats');
      expect(find.byType(ChatStage), findsNothing);
      expect(find.text('Not about a book'), findsNothing);
      expect(tester.takeException(), isNull);
    });
  });
}
