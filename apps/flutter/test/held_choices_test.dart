import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/returning.dart';
import 'package:wordperch_playground/reader/chats/actions.dart';
import 'package:wordperch_playground/reader/chats/projects.dart';
import 'package:wordperch_playground/reader/chats/room_page.dart';
import 'package:wordperch_playground/reader/chats/stage.dart';
import 'package:wordperch_playground/reader/contents/rows.dart';
import 'package:wordperch_playground/reader/corners/place_pill.dart';
import 'package:wordperch_playground/reader/cover_press.dart';
import 'package:wordperch_playground/reader/held_bar.dart';
import 'package:wordperch_playground/reader/held_book.dart';
import 'package:wordperch_playground/reader/mini_player.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/studio/chat_preview/server.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';
import 'package:wordperch_playground/ui/menu_hold.dart';
import 'package:wordperch_playground/ui/press.dart';

import 'support/evening.dart';
import 'support/phone_tour.dart';
import 'support/recording.dart';
import 'support/return_page.dart';

const _screen = Size(402, 874);

void main() {
  setUpAll(PhoneTour.loadFonts);

  Set<String> direct(SemanticsNode node) => {
    for (final id
        in node.getSemanticsData().customSemanticsActionIds ?? const <int>[])
      ?CustomSemanticsAction.getAction(id)?.label,
  };

  Future<void> compare(
    PhoneTour tour,
    Finder place, {
    required bool lists,
    Set<String> tapDoes = const {},
  }) async {
    final tester = tour.tester;
    final press = find
        .descendant(
          of: place,
          matching: find.byWidgetPredicate(
            (it) => it is Press && (it.onLongPress ?? it.held) != null,
          ),
          matchRoot: true,
        )
        .hitTestable()
        .first;
    final node = tester.getSemantics(press);
    final offered = direct(node), name = node.label;
    expect(
      node.getSemanticsData().hasAction(SemanticsAction.longPress),
      isTrue,
      reason: 'a screen reader can open the menu',
    );
    expect(find.byType(MenuChoice), findsNothing);
    node.owner!.performAction(node.id, SemanticsAction.longPress);
    await tour.settle(30);
    final choices = {
      for (final choice in tester.widgetList<MenuChoice>(
        find.byType(MenuChoice),
      ))
        choice.name.split('. ').first,
    };
    expect(choices, isNotEmpty);
    expect(offered.isNotEmpty, lists, reason: '$offered');
    if (lists) expect(offered, choices.difference(tapDoes));
    final heard = [
      for (final node in tester.semantics.simulatedAccessibilityTraversal())
        node.label.split('. ').first,
    ];
    expect(heard, containsAll(choices), reason: 'a screen reader finds them');
    await tester.binding.handlePopRoute();
    await tour.settle(30);
    expect(find.byType(MenuChoice), findsNothing);
    expect(
      tester.semantics.simulatedAccessibilityTraversal().map((it) => it.label),
      contains(name),
      reason: 'the page can be heard again',
    );
  }

  for (final days in [0, 5]) {
    testWidgets('the title of a book, $days days later', (tester) async {
      await returning(tester, SampleReturns(away: Duration(days: days)), (
        tour,
        r,
      ) async {
        await compare(tour, find.byType(PlacePill), lists: true);
      });
    });
  }

  testWidgets('the title of a book offers to catch up', (tester) async {
    await returning(
      tester,
      SampleReturns(away: const Duration(days: 5), answer: CatchUpAnswer.ready),
      (tour, r) async {
        final title = tester.getSemantics(
          find
              .descendant(
                of: find.byType(PlacePill),
                matching: find.byType(Press),
              )
              .first,
        );
        expect(direct(title), {'Catch me up', 'About the book', 'Contents'});
      },
    );
  });

  testWidgets('a cover', (tester) async {
    await PhoneTour.run(tester, screen: _screen, (tour) async {
      await tour.allBooks();
      await tour.settle(20);
      await compare(tour, find.byType(CoverPress), lists: false);
    });
  });

  testWidgets('the bar with the book last read', (tester) async {
    await PhoneTour.run(tester, screen: _screen, (tour) async {
      await tour.tap('Library');
      await tour.settle(20);
      await compare(tour, find.byType(HeldBar), lists: false);
    });
  });

  testWidgets('the player at the bottom', (tester) async {
    await evening(tester, (evening) async {
      final tour = evening.tour;
      await tester.binding.handlePopRoute();
      await tour.settle(20);
      await tour.tap('Library');
      await tour.settle(24);
      final facts = tester.widget<HeldBar>(find.byType(HeldBar).first).facts;
      (facts as HeldBook).session.playRecording!(
        Recording(
          names: const ['Harbour', 'Open sea'],
          leftInBook: const Duration(hours: 2),
        )..chapterHere = 1,
      );
      await tour.settle(24);
      await tester.binding.handlePopRoute();
      await tour.settle(24);
      await compare(tour, find.byType(MiniPlayer), lists: false);
    });
  });

  testWidgets('a chapter in the contents', (tester) async {
    await PhoneTour.run(tester, screen: _screen, novel: SampleNovel(), (
      tour,
    ) async {
      await tour.show(ReadingPage(tour.session, tour.book, null));
      await tour.settle(60);
      await tester.tap(find.byType(PlacePill));
      await tour.settle(20);
      await compare(tour, find.byType(ChapterRow), lists: true);
    });
  });

  testWidgets('a chat and a book of a project', (tester) async {
    await PhoneTour.run(
      tester,
      screen: _screen,
      chats: ChatPreviewState()..projects = true,
      (tour) async {
        await tour.tap('Chats');
        tester.widget<ChatStage>(find.byType(ChatStage)).toggleHistory(true);
        await tour.settle(20);
        await compare(tour, find.byType(ChatActions), lists: true);
        await tester.tap(
          find.bySemanticsLabel(RegExp('^Books about water')).first,
        );
        await tour.settle(20);
        await tester.dragUntilVisible(
          find.byType(ProjectShelf),
          find.byType(RoomPage),
          const Offset(0, -160),
        );
        await tour.settle(6);
        await compare(
          tour,
          find.descendant(
            of: find.byType(ProjectShelf),
            matching: find.byWidgetPredicate(
              (it) => it is Press && it.name == 'The River Gate',
            ),
          ),
          lists: true,
          tapDoes: {'Open book'},
        );
      },
    );
  });
}
