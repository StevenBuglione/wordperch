import 'dart:async';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/chat_attachment.dart';
import 'package:wordperch_playground/reader/composer/chips.dart';
import 'package:wordperch_playground/reader/composer/composer.dart';
import 'package:wordperch_playground/reader/composer/desk.dart';

import 'package:wordperch_playground/reader/composer/panels.dart';
import 'package:wordperch_playground/reader/composer/quote_block.dart';
import 'package:wordperch_playground/speech/speech_input.dart';
import 'package:wordperch_playground/ui/selectable_words.dart';

import 'support/phone_tour.dart';

const phone = Size(402, 874);
const _question = 'Why does the map matter?';
final _pictures = Platform.environment['COMPOSER_PICTURES'];

class _Hearing implements SpeechInput {
  @override
  final level = ValueNotifier<double>(0);
  @override
  final ValueNotifier<String> words = ValueNotifier('');
  @override
  Future<bool> available() async => true;
  @override
  Future<bool> start(VoidCallback ended) {
    words.value = 'who has the';
    return Completer<bool>().future;
  }

  @override
  Future<String> finish() async => 'who has the second key?';
  @override
  void cancel() => words.value = '';
  @override
  void dispose() {}
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  final field = find.descendant(
    of: find.byType(Composer),
    matching: find.byType(EditableText),
  );

  final refusal = find.text('You can add up to 10 items');

  Future<void> visit(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour, ChatDesk desk) body, {
    Size screen = phone,
  }) => PhoneTour.run(tester, screen: screen, (tour) async {
    await tour.tap('Chats');
    if (screen != phone) await tour.tap('New chat');
    final desk = tester.widget<Composer>(find.byType(Composer)).desk..fresh();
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

  Future<bool> enter(WidgetTester tester, {bool shift = false}) async {
    if (shift) await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
    final taken = await tester.sendKeyDownEvent(LogicalKeyboardKey.enter);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.enter);
    if (shift) await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
    return taken;
  }

  testWidgets(
    'Enter sends on a computer, and with Shift it is left to add a line',
    variant: const TargetPlatformVariant({
      TargetPlatform.linux,
      TargetPlatform.macOS,
    }),
    (tester) async {
      await visit(tester, screen: const Size(1440, 900), (tour, desk) async {
        await tester.enterText(field, _question);
        expect(await enter(tester, shift: true), isFalse);
        await tour.settle();
        expect(desk.draft.text, _question);
        expect(desk.chat.messages, isEmpty);
        await tester.enterText(field, '$_question\nAnd who drew it?');
        expect(await enter(tester), isTrue);
        await tour.settle();
        expect(desk.draft.text, isEmpty);
        final sent = (desk.chat.messages.first['parts'] as List).first as Map;
        expect(sent['text'], '$_question\nAnd who drew it?');
        unawaited(desk.chat.stop());
        await tour.settle(40);
      });
    },
  );

  for (final (name, screen) in const [
    ('phone', phone),
    ('tablet', Size(1194, 834)),
  ]) {
    testWidgets(
      'the return key on a $name is left to add a line',
      variant: const TargetPlatformVariant({
        TargetPlatform.iOS,
        TargetPlatform.android,
      }),
      (tester) async {
        await visit(tester, screen: screen, (tour, desk) async {
          await tester.enterText(field, _question);
          expect(await enter(tester), isFalse);
          await tour.settle();
          expect(desk.draft.text, _question);
          expect(desk.chat.messages, isEmpty);
          expect(
            tester.widget<EditableText>(field).textInputAction,
            TextInputAction.newline,
          );
        });
      },
    );
  }

  testWidgets('ten excerpts fit, each capped and each with its own chip', (
    tester,
  ) async {
    await visit(tester, (tour, desk) async {
      for (var i = 1; i <= 11; i++) {
        desk.attach(ChatAttachment.quote('Excerpt $i. ${'The tide. ' * 300}'));
      }
      await tour.settle();
      expect(desk.attachments, hasLength(10));
      expect(desk.attachments.last.body, startsWith('Excerpt 10.'));
      for (final item in desk.attachments) {
        expect(item.body!.length, ChatAttachment.quoteLimit);
      }
      final chips = find.byType(QuoteBlock, skipOffstage: false);
      expect(chips, findsNWidgets(10));
      expect(refusal, findsOneWidget);
      expect(
        tester.getSemantics(refusal),
        isSemantics(label: 'You can add up to 10 items', isLiveRegion: true),
      );
      desk.detach(desk.attachments.last);
      await tour.settle();
      expect(refusal, findsNothing);
      desk.attach(ChatAttachment.quote('Excerpt 12.'));
      await tour.settle();
      expect(desk.attachments.last.body, 'Excerpt 12.');
      expect(refusal, findsNothing);
    });
  });

  testWidgets('long excerpts stay on the screen and the first can be removed', (
    tester,
  ) async {
    await visit(tester, (tour, desk) async {
      tester.view.viewInsets = const FakeViewPadding(bottom: 336);
      addTearDown(tester.view.resetViewInsets);
      for (var i = 1; i <= 10; i++) {
        desk.attach(ChatAttachment.quote('Excerpt $i. ${'The tide. ' * 90}'));
      }
      await tour.settle(30);
      final room = tester.getRect(find.byType(Composer));
      expect(room.top, greaterThan(62));
      expect(room.bottom, lessThan(phone.height - 336));
      final blocks = find.byType(QuoteBlock);
      expect(blocks.last.hitTestable(), findsOneWidget);
      await tester.drag(blocks.last, const Offset(0, 1200));
      await tour.settle();
      final first = find.descendant(
        of: blocks.first,
        matching: find.byIcon(Icons.close_rounded),
      );
      await tester.tap(first.hitTestable());
      await tour.settle();
      expect(desk.attachments, hasLength(9));
      expect(desk.attachments.first.body, startsWith('Excerpt 2.'));
    });
  });

  testWidgets('words picked out of an answer become a chip', (tester) async {
    await visit(tester, (tour, desk) async {
      await tester.enterText(field, _question);
      unawaited(desk.send());
      for (var i = 0; i < 200 && (i == 0 || desk.answering); i++) {
        await tester.pump(const Duration(milliseconds: 200));
      }
      await tour.settle(40);
      final prose = find
          .descendant(
            of: find.byType(SelectableWords),
            matching: find.byType(RichText),
          )
          .hitTestable()
          .first;
      final said = tester.widget<RichText>(prose).text.toPlainText();
      await tester.longPressAt(tester.getTopLeft(prose) + const Offset(30, 12));
      await tour.settle();
      await tester.tap(find.text('Ask about this'));
      await tour.settle();
      expect(desk.attachments, hasLength(1));
      final picked = desk.attachments.single.body!;
      expect(picked, isNotEmpty);
      expect(said, contains(picked));
      expect(find.byType(QuoteBlock), findsOneWidget);
    });
  });

  testWidgets('a long paste beside ten excerpts stays in the field', (
    tester,
  ) async {
    await visit(tester, (tour, desk) async {
      for (var i = 1; i <= 10; i++) {
        desk.attach(ChatAttachment.quote('Excerpt $i.'));
      }
      final pasted = 'The tide went out twice that night. ' * 30;
      await tester.enterText(field, '$_question ');
      await tester.enterText(field, '$_question $pasted');
      await tour.settle();
      expect(desk.attachments, hasLength(10));
      expect(desk.draft.text, '$_question $pasted');
      expect(refusal, findsOneWidget);
      if (_pictures case final folder?) {
        await tour.loadPictures();
        await tour.photograph('$folder/full.png');
      }
    });
  });

  testWidgets('a slash lists what WordPerch can do and an at sign the models', (
    tester,
  ) async {
    await visit(tester, (tour, desk) async {
      final lines = find.byType(PanelLine);
      List<String> titles() => [
        for (final line in tester.widgetList<PanelLine>(lines)) line.title,
      ];
      await tester.enterText(field, '/');
      await tour.settle();
      expect(titles(), ['Recap', 'Quiz me', 'X-Ray', 'Explain']);
      await tester.enterText(field, '/re');
      await tour.settle();
      expect(titles(), ['Recap']);
      await tester.enterText(field, '@');
      await tour.settle();
      final other = tester
          .widgetList<PanelLine>(lines)
          .firstWhere((line) => !line.checked);
      await tester.tap(find.text(other.title).last);
      await tour.settle();
      expect(desk.chat.selected!.label, other.title);
      expect(desk.draft.text, isEmpty);
      expect(lines, findsNothing);
    });
  });

  testWidgets('dictation writes into the field and Talk is its own button', (
    tester,
  ) async {
    await runZoned(
      () => visit(tester, (tour, desk) async {
        expect(find.bySemanticsLabel('Dictate'), findsOneWidget);
        expect(find.bySemanticsLabel('Talk'), findsOneWidget);
        await tour.tap('Dictate');
        expect(find.text('who has the'), findsOneWidget);
        await tour.tap('Done');
        await tour.settle();
        expect(desk.draft.text, 'who has the second key?');
        expect(desk.chat.messages, isEmpty);
        desk.draft.clear();
        await tour.settle();
        await tour.tap('Dictate');
        await tour.tap('Cancel');
        await tour.settle();
        expect(desk.draft.text, isEmpty);
      }),
      zoneValues: {SpeechInput: _Hearing.new},
    );
  });
}
