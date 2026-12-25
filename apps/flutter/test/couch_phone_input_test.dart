import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/chat_answer.dart';
import 'package:wordperch_playground/reader/couch/answer.dart';
import 'package:wordperch_playground/reader/couch/talk.dart';
import 'package:wordperch_playground/reader/guest/guest.dart';
import 'package:wordperch_playground/reader/guest/stage.dart';

import 'support/couch.dart';

const _near = {
  'display/phone': {'near': true},
};

void main() {
  TvGuest guestOf(WidgetTester tester) =>
      tester.widget<CouchTalk>(find.byType(CouchTalk).last).session.tv!.guest;

  Future<String> openChat(Couch couch) async {
    await couch.menu('Chats');
    await couch.along(
      Remote.arrowDown,
      'The missing bridge, The River Gate',
      most: 3,
    );
    await couch.press(Remote.select);
    await couch.settle(10);
    return couch.tester
            .widget<CouchTalk>(find.byType(CouchTalk).last)
            .chat
            .thread!['id']
        as String;
  }

  testWidgets('an open chat waits for the phone, and a closed one does not', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await couch.menu('Chats');
      final guest = guestOf(tester)..takesHandoffs = true;
      await couch.settle();
      expect(guest.handoff, isNull, reason: 'Only the list was open');
      final chat = await openChat(couch);
      expect(guest.handoff?.kind, 'chat');
      expect(guest.handoff?.target, chat);
      expect(find.text('Talk or type on your phone'), findsOneWidget);
      expect(find.text('Use the TV’s keyboard'), findsOneWidget);
      guest.took(guest.handoff!.id);
      await couch.settle(8);
      expect(find.text('Your phone is ready'), findsOneWidget);
      expect(guest.handoff, isNull);
      await couch.back();
      await couch.settle(10);
      expect(guest.handoff, isNull);
    }, replies: _near);
  });

  testWidgets('a new question tells the phone which book it is about', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await couch.menu('Chats');
      final guest = guestOf(tester)..takesHandoffs = true;
      await couch.along(Remote.arrowUp, 'New question', most: 9);
      await couch.press(Remote.select);
      await couch.settle(10);
      expect(guest.handoff?.kind, 'chat');
      expect(guest.handoff?.target, isNull);
      expect(guest.handoff?.bookId, isNotNull);
      await couch.back();
      await couch.settle(10);
      expect(guest.handoff, isNull, reason: 'The offer stayed on the phone');
    }, replies: _near);
  });

  testWidgets('what the phone asks opens in the chat page itself', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      final chat = await openChat(couch);
      final said = find.byType(CouchAnswer).evaluate().length;
      final words = bodyText(
        tester.widget<CouchAnswer>(find.byType(CouchAnswer).last).message,
      );
      await couch.back();
      final guest = guestOf(tester)..takesHandoffs = true;
      await couch.along(Remote.arrowUp, 'New question', most: 12);
      await couch.press(Remote.select);
      await couch.settle(10);
      await couch.back();
      await couch.along(Remote.arrowDown, 'Reading a map', most: 6);
      await couch.press(Remote.select);
      await couch.settle(10);
      guest.show(chat);
      await couch.settle(10);
      expect(find.byType(GuestStage), findsNothing);
      expect(
        tester
            .widget<CouchTalk>(find.byType(CouchTalk).last)
            .chat
            .thread!['id'],
        chat,
      );
      expect(find.byType(CouchAnswer), findsNWidgets(said));
      expect(
        bodyText(
          tester.widget<CouchAnswer>(find.byType(CouchAnswer).last).message,
        ),
        words,
      );
      guest.hear(on: true);
      await couch.settle(6);
      expect(find.byType(GuestStage), findsNothing);
      expect(find.text('Listening on your phone'), findsOneWidget);
      guest.hear(on: false);
      await couch.settle(6);
    }, replies: _near);
  });

  testWidgets('without a phone the TV asks as before', (tester) async {
    await Couch.app(
      tester,
      (couch) async {
        await openChat(couch);
        guestOf(tester).takesHandoffs = true;
        await couch.settle(80);
        expect(find.text('Type on your phone'), findsOneWidget);
        expect(find.text('Talk or type on your phone'), findsNothing);
      },
      replies: {
        'display/phone': {'near': false},
      },
    );
  });
}
