import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/chats/project_sheet.dart';
import 'package:wordperch_playground/reader/chats/room_page.dart';
import 'package:wordperch_playground/reader/chats/rooms.dart';
import 'package:wordperch_playground/reader/chats/stage.dart';
import 'package:wordperch_playground/reader/wide/chats.dart';
import 'package:wordperch_playground/studio/chat_preview/projects.dart';
import 'package:wordperch_playground/studio/chat_preview/server.dart';

import 'support/couch.dart';
import 'support/phone_tour.dart';
import 'support/plain_titles.dart';

const _name = 'Books about water';

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> photograph(PhoneTour tour, String name) async {
    final folder = Platform.environment['PROJECT_PICTURES'];
    if (folder == null) return;
    await tour.loadPictures();
    await tour.photograph('$folder/$name.png');
  }

  for (final (window, scale) in const [
    (Size(1440, 900), 1.0),
    (Size(1194, 834), 1.0),
    (Size(834, 1194), 1.0),
    (Size(1440, 900), 1.9),
  ]) {
    final name = '${window.width.round()}-$scale';
    testWidgets(
      'a project opens beside the chats at $window and $scale',
      variant: const TargetPlatformVariant({TargetPlatform.linux}),
      (tester) async {
        await PhoneTour.run(
          tester,
          screen: window,
          textScale: scale,
          chats: ChatPreviewState()..projects = true,
          (tour) async {
            await tour.tap('Chats');
            await tour.settle(20);
            final stage = tester.widget<ChatStage>(find.byType(ChatStage));
            if (find.byType(WideChats).evaluate().isEmpty) {
              stage.toggleHistory(true);
              await tour.settle();
            }
            await photograph(tour, 'wide-chats-$name');
            await tester.tap(find.bySemanticsLabel(RegExp('^$_name')).first);
            await tour.settle(24);
            expect(find.byType(RoomPage), findsOneWidget);
            expect(stage.rooms.room, isA<ProjectRoom>());
            expect(plainTitles(tester), isEmpty);
            await photograph(tour, 'wide-project-$name');
            final chat = find.text('Is the keeper telling the truth').last;
            await Scrollable.ensureVisible(tester.element(chat), alignment: .3);
            await tour.settle(6);
            await tester.tap(chat);
            await tour.settle(24);
            expect(
              stage.rooms.desk.chat.thread!['project'],
              SampleProjects.water,
            );
            await photograph(tour, 'wide-chat-$name');
          },
        );
      },
    );
  }

  testWidgets(
    'a project is made beside the chats',
    variant: const TargetPlatformVariant({TargetPlatform.linux}),
    (tester) async {
      await PhoneTour.run(
        tester,
        screen: const Size(1440, 900),
        chats: ChatPreviewState()..projects = true,
        (tour) async {
          await tour.tap('Chats');
          await tour.settle(20);
          await tester.tap(find.bySemanticsLabel(RegExp('^New project')).first);
          await tour.settle(20);
          expect(find.byType(ProjectForm), findsOneWidget);
          expect(plainTitles(tester), isEmpty);
          await photograph(tour, 'wide-new');
        },
      );
    },
  );

  testWidgets('the TV goes on with a chat of a project and opens its books', (
    tester,
  ) async {
    await PhoneTour.run(
      tester,
      screen: const Size(1920, 1080),
      tv: true,
      chats: ChatPreviewState()..projects = true,
      (tour) async {
        final couch = Couch(tester);
        await couch.menu('Chats');
        await couch.settle(20);
        final row = find.bySemanticsLabel(
          RegExp('^Is the keeper telling the truth, $_name'),
        );
        for (var i = 0; i < 40 && row.evaluate().isEmpty; i++) {
          await couch.press(Remote.arrowDown);
        }
        await couch.along(
          Remote.arrowDown,
          'Is the keeper telling the truth, $_name',
        );
        await couch.press(Remote.select);
        await couch.settle(20);
        expect(find.text(_name), findsWidgets);
        await photograph(tour, 'tv-chat');
        await couch.along(Remote.arrowDown, 'The River Gate', most: 12);
        await photograph(tour, 'tv-books');
        await couch.press(Remote.select);
        await couch.settle(20);
        await photograph(tour, 'tv-book');
        expect(find.text('Where this comes from'), findsNothing);
      },
    );
  });
}
