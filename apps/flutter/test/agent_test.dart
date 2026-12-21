import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/experiments/app/destination.dart';
import 'package:wordperch_playground/experiments/features/accounts/account_routes.dart';
import 'package:wordperch_playground/experiments/features/ask/agent_tools.dart';
import 'package:wordperch_playground/experiments/features/ask/conversations.dart';
import 'package:wordperch_playground/experiments/presets.dart';

import 'library_test.dart' show click, visit;
import 'review_test.dart' show start, button;

void main() {
  test(
    'history identifies scripted topics but preserves a custom question',
    () {
      final chats = Conversations();
      addTearDown(chats.dispose);
      const scope = ReadingScope.free();
      chats.advance(Example.free, scope, 'sample');
      expect(chats.current.title, 'Remembering what you read');
      chats.advance(Example.result, scope, 'sample');
      expect(chats.current.title, 'Remembering what you read');
      chats.advance(
        Example.free,
        scope,
        'sample',
        prompt: 'Why was the key left?',
        follow: false,
      );
      expect(chats.current.title, 'Why was the key left?');
      chats.advance(
        Example.recap,
        ReadingScope.from(0),
        'sample',
        follow: false,
      );
      expect(chats.current.title, 'The story so far');
    },
  );
  test('filtered history searches all turns and forks independently', () {
    final chats = Conversations();
    chats.record(2, 'First', 'Initially');
    chats.record(2, 'Second', 'Finally', follow: true);
    chats.search('finally');
    expect(chats.results.single.turns.length, 2);
    chats.duplicate(fork: true);
    chats.edit((t) {
      t.archived = true;
      t.turns.removeLast();
    });
    expect(chats.results.single.turns.length, 2);
    chats.search('');
    chats.filter(HistoryGroup.archive);
    expect(chats.results.single.title, 'First · Branch');
    chats.remove();
    expect(chats.results, isEmpty);
    chats.dispose();
  });
  for (final d in Display.values) {
    testWidgets('${d.name} agent tools stay private on TV', (t) async {
      for (final page in {
        ...agentTools,
        Destination.chats,
        Destination.sceneHistory,
      }) {
        await visit(t, d, page);
        expect(t.takeException(), isNull, reason: page.name);
        expect(
          find.byType(PrivateHandoff),
          d.couch && page.personal ? findsOneWidget : findsNothing,
          reason: page.name,
        );
      }
    });
    testWidgets('${d.name} remote playback is opt in', (t) async {
      for (final page in [Destination.wrist, Destination.drive]) {
        await visit(t, d, page);
        expect(button('Play'), findsOneWidget);
        await click(t, 'Next phrase');
        expect(find.textContaining('4:22'), findsOneWidget);
      }
    });
  }
  testWidgets('question, follow up, view sources and reopen edited chat', (
    t,
  ) async {
    await start(t, Display.web, Scene.ask, still: true);
    for (final q in ['Where is the key?', 'Who is at the gate?']) {
      await t.enterText(find.byType(TextField), q);
      await t.pump();
      await click(t, 'Send');
    }
    expect(find.text('Where is the key?'), findsOneWidget);
    await click(t, 'Sonnet 5.5   ·   Sources & steps');
    await click(t, 'Source activity');
    expect(find.textContaining('No later chapters'), findsOneWidget);
    await click(t, 'Back');
    await click(t, 'Conversation options');
    await click(t, 'Rename');
    await t.enterText(find.byType(TextField), 'A crossing');
    await t.pump();
    await click(t, 'Save name');
    expect(find.text('A crossing'), findsOneWidget);
  });
  testWidgets('voice action is reversible and discard preserves reading', (
    t,
  ) async {
    await visit(t, Display.phone, Destination.command);
    await click(t, 'Add bookmark');
    expect(find.text('Bookmark added'), findsOneWidget);
    await click(t, 'Undo');
    await click(t, 'Cancel');
    await click(t, 'Discard');
    expect(find.text('Chapter 7'), findsOneWidget);
  });
}
