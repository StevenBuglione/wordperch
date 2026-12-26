import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/chat/message.dart';
import 'package:wordperch_playground/reader/couch/talk.dart';
import 'package:wordperch_playground/reader/thinking/line.dart';
import 'package:wordperch_playground/studio/chat_preview/server.dart';
import 'package:wordperch_playground/studio/chat_preview/television.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<Set<String>> played(
    WidgetTester tester,
    String name, {
    required String ends,
  }) async {
    final lines = <String>{};
    final server = ChatPreviewState();
    await PhoneTour.run(
      tester,
      tv: true,
      chats: server,
      screen: const Size(1920, 1080),
      edges: FakeViewPadding.zero,
      (tour) async {
        await tour.visit(['ask', tour.book.id]);
        await tour.settle(20);
        CouchTalkState page() =>
            tester.state<CouchTalkState>(find.byType(CouchTalk).last);
        tour.start(thinkOnTelevision(page, server, name));
        for (var i = 0; i < 200; i++) {
          await tester.pump(const Duration(milliseconds: 100));
          if (find.byType(StepsLine).evaluate().isNotEmpty) {
            lines.add(tester.widget<StepsLine>(find.byType(StepsLine)).label);
          }
          expect(find.byType(ThinkingLine), findsNothing);
          expect(find.textContaining('two sheets'), findsNothing);
        }
        expect(find.textContaining(ends, findRichText: true), findsWidgets);
      },
    );
    return lines;
  }

  testWidgets('a scripted answer names each step on the TV view', (
    tester,
  ) async {
    final lines = await played(
      tester,
      'think-thinking',
      ends: 'Keep an eye on that empty corner.',
    );
    expect(lines, contains('Thinking…'));
    expect(lines.where((line) => line.startsWith('Reading')), isNotEmpty);
  });

  testWidgets('a stopped answer says so on the TV view', (tester) async {
    await played(tester, 'think-stopped', ends: 'Stopped');
  });
}
