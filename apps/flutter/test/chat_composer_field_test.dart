import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/chat_attachment.dart';
import 'package:wordperch_playground/reader/chats/stage.dart';
import 'package:wordperch_playground/reader/composer/chips.dart';
import 'package:wordperch_playground/reader/composer/composer.dart';
import 'package:wordperch_playground/reader/composer/desk.dart';

import 'support/phone_tour.dart';

const phone = Size(402, 874);

void main() {
  setUpAll(PhoneTour.loadFonts);

  final field = find.descendant(
    of: find.byType(Composer),
    matching: find.byType(EditableText),
  );

  Future<void> visit(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour, ChatDesk desk) body,
  ) => PhoneTour.run(tester, screen: phone, (tour) async {
    await tour.tap('Chats');
    final desk = tester.widget<ChatStage>(find.byType(ChatStage)).rooms.desk
      ..fresh();
    await tour.settle();
    await body(tour, desk);
  });

  testWidgets('a long paste becomes a chip and goes with the question', (
    tester,
  ) async {
    await visit(tester, (tour, desk) async {
      final pasted = 'The tide went out twice that night. ' * 30;
      await tester.enterText(field, 'What does this mean?');
      await tester.enterText(field, 'What does this mean? $pasted');
      await tour.settle();
      expect(desk.draft.text, 'What does this mean?');
      expect(desk.attachments.single.kind, AttachmentKind.paste);
      expect(find.byType(AttachmentChip), findsOneWidget);
      expect(find.text('Pasted text'), findsOneWidget);
      desk.detach(desk.attachments.single);
      await tour.settle();
      expect(find.byType(AttachmentChip), findsNothing);
      expect(desk.draft.text, 'What does this mean?');
      await tester.enterText(field, 'What does this mean? $pasted');
      await tour.settle();
      unawaited(desk.send());
      await tour.settle();
      final question = tour.chats.thread(
        desk.chat.thread!['id'] as String,
      )!['title'];
      expect(question, startsWith('What does this mean'));
      expect(desk.attachments, isEmpty);
      final sent = (desk.chat.messages.first['parts'] as List).first as Map;
      expect(sent['text'], 'What does this mean?\n\n${pasted.trim()}');
      unawaited(desk.chat.stop());
      await tour.settle(40);
    });
  });

  testWidgets('the field grows with its lines and then scrolls', (
    tester,
  ) async {
    await visit(tester, (tour, desk) async {
      Future<double> tall(int lines) async {
        await tester.enterText(field, List.filled(lines, 'line').join('\n'));
        await tour.settle(24);
        return tester.getSize(field).height;
      }

      final one = await tall(1), three = await tall(3);
      final most = await tall(9), more = await tall(13);
      expect(three, greaterThan(one * 2));
      expect(most, greaterThan(three));
      expect(more, most);
      final scroll = tester.widget<EditableText>(field).scrollController!;
      expect(scroll.position.maxScrollExtent, greaterThan(0));
      expect(
        tester.widget<EditableText>(field).textInputAction,
        TextInputAction.newline,
      );
    });
  });

  testWidgets('Stop ends the answer', (tester) async {
    await visit(tester, (tour, desk) async {
      await tester.enterText(field, 'Why does the map matter?');
      unawaited(desk.send());
      for (var i = 0; i < 60; i++) {
        await tester.pump(const Duration(milliseconds: 100));
      }
      expect(desk.answering, isTrue);
      await tour.tap('Stop answering');
      await tour.settle(40);
      expect(desk.answering, isFalse);
      final id = desk.chat.thread!['id'] as String;
      expect(tour.chats.thread(id)!['liveTask'], isNull);
      expect(find.text('Stop answering'), findsNothing);
    });
  });
}
