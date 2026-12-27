import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/chats/line.dart';
import 'package:wordperch_playground/reader/chats/rooms.dart';
import 'package:wordperch_playground/reader/chats/stage.dart';

import 'support/phone_tour.dart';

const phone = Size(402, 874);

void main() {
  setUpAll(PhoneTour.loadFonts);

  ChatStage stage(PhoneTour tour) =>
      tour.tester.widget<ChatStage>(find.byType(ChatStage));

  Future<void> visit(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour, ChatRooms rooms) body,
  ) => PhoneTour.run(tester, screen: phone, (tour) async {
    await tour.tap('Chats');
    stage(tour).toggleHistory(true);
    await tour.settle();
    await body(tour, stage(tour).rooms);
  });

  Finder row(String title) =>
      find.ancestor(of: find.text(title), matching: find.byType(ChatLine));

  Finder dotted(String title) =>
      find.bySemanticsLabel(RegExp('^$title, New answer'));

  Future<void> hold(PhoneTour tour, String title, String choice) async {
    await Scrollable.ensureVisible(
      tour.tester.element(row(title).first),
      alignment: .5,
    );
    await tour.settle(4);
    await tour.tester.longPress(row(title).first);
    await tour.settle();
    await tour.tester.tap(find.text(choice).last);
    await tour.settle(20);
  }

  testWidgets('an answer that finishes in another chat leaves a dot there', (
    tester,
  ) async {
    await visit(tester, (tour, rooms) async {
      const title = 'Who has the second key';
      final chat = rooms.chats!.firstWhere((c) => c.id == 'ferry');
      expect((chat.title, chat.unread), (title, false));
      expect(dotted(title), findsNothing);
      unawaited(rooms.open(chat));
      stage(tour).toggleHistory(false);
      await tour.settle(20);
      rooms.desk.write('Why does the map matter?');
      unawaited(rooms.desk.send());
      await tour.settle();
      stage(tour).toggleHistory(true);
      await tour.settle();
      expect(rooms.chats!.firstWhere((c) => c.id == 'ferry').live, isTrue);
      for (var i = 0; i < 400; i++) {
        await tester.pump(const Duration(milliseconds: 100));
        if (!rooms.chats!.firstWhere((c) => c.id == 'ferry').live) break;
      }
      await tour.settle(20);
      expect(rooms.chats!.firstWhere((c) => c.id == 'ferry').unread, isTrue);
      expect(dotted(title), findsWidgets);
      unawaited(rooms.open(rooms.chats!.firstWhere((c) => c.id == 'ferry')));
      await tour.settle(20);
      expect(rooms.chats!.firstWhere((c) => c.id == 'ferry').unread, isFalse);
    });
  });

  testWidgets('a chat’s menu names, pins, marks and deletes it', (
    tester,
  ) async {
    await visit(tester, (tour, rooms) async {
      const title = 'Who has the second key', named = 'Jory and the key';
      await hold(tour, title, 'Rename');
      await tester.enterText(find.byType(EditableText).last, named);
      await tester.testTextInput.receiveAction(TextInputAction.done);
      await tour.settle(20);
      expect(tour.chats.thread('ferry')!['title'], named);
      expect(row(named), findsWidgets);
      await hold(tour, named, 'Pin');
      expect(tour.chats.thread('ferry')!['pinned'], isTrue);
      await hold(tour, named, 'Mark as unread');
      expect(rooms.chats!.firstWhere((c) => c.id == 'ferry').unread, isTrue);
      await hold(tour, named, 'Delete');
      expect(rooms.chats!.map((c) => c.id), isNot(contains('ferry')));
    });
  });

  testWidgets('Search finds a chat by words said in it', (tester) async {
    await visit(tester, (tour, rooms) async {
      await tour.tap('Search chats');
      await tour.settle();
      await tester.enterText(find.byType(EditableText).last, 'drawer empty');
      await tour.settle(40);
      expect(row('Who has the second key'), findsOneWidget);
      expect(row('Is the keeper telling the truth'), findsNothing);
      await tester.enterText(find.byType(EditableText).last, 'zeppelin');
      await tour.settle(40);
      expect(find.text('No chats match “zeppelin”'), findsOneWidget);
    });
  });
}
