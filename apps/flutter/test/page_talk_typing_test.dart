import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/notebook/block.dart';
import 'package:wordperch_playground/domain/notebook/note_page.dart';

import 'queue_fixture.dart';
import 'support/fake_pages.dart';
import 'support/talking_page.dart';

enum Order { typedFirst, noteFirst, replyLate, closedBeforeSaved }

void main() {
  for (final order in Order.values) {
    for (final merges in [false, true]) {
      testWidgets('typed words and the new note both stay: ${order.name}, '
          'merged by the ${merges ? 'server' : 'app'}', (t) async {
        t.view
          ..devicePixelRatio = 1
          ..physicalSize = const Size(390, 844);
        addTearDown(t.view.reset);
        final remote = FakePages()..merges = merges;
        remote.pages['p'] = const NotePage(
          card: PageCard({'id': 'p', 'title': 'Tides', 'revision': 1}),
          blocks: [
            PageBlock(id: 'a', text: 'The map is wrong.'),
            PageBlock(id: 'b', text: 'The river is wider.'),
          ],
        );
        final kept = MemoryStore();
        final open = await TalkingPage.open(t, remote, kept);
        Finder line(String words) => find.text(words, findRichText: true);
        Future<void> pass() async {
          for (var i = 0; i < 40; i++) {
            await t.pump(const Duration(milliseconds: 50));
          }
        }

        await t.tapAt(t.getCenter(line('The map is wrong.').first));
        await t.pump(const Duration(milliseconds: 600));
        final field = find.byType(EditableText);
        await t.enterText(field, 'The map is wrong. I think');
        await pass();
        expect(remote.pages['p']!.blocks.first.text, endsWith('I think'));

        final held = Completer<void>();
        switch (order) {
          case Order.typedFirst:
            break;
          case Order.noteFirst || Order.closedBeforeSaved:
            remote.slowSend = held.future;
          case Order.replyLate:
            remote.slowReply = held.future;
        }
        const typed = 'The map is wrong. I think so.';
        await t.enterText(field, typed);
        await pass();
        final before = order == Order.typedFirst || order == Order.replyLate;
        expect(remote.pages['p']!.blocks.first.text == typed, before);

        remote.elsewhere('p', [
          ...remote.pages['p']!.blocks,
          const PageBlock(id: 'n', text: 'Mara knew.', byAgent: true),
        ]);
        final revision = remote.pages['p']!.revision;
        unawaited(open.note.shows('p', 'c1', revision));
        await pass();
        final done = find.byIcon(Icons.check);
        await t.tap(done.last);
        await pass();
        expect(find.byType(EditableText), findsNothing);
        expect(line(typed), findsOneWidget);

        if (order != Order.closedBeforeSaved) {
          held.complete();
          await pass();
          expect(line(typed), findsOneWidget);
          expect(line('Mara knew.'), findsOneWidget);
          expect(open.writer.unsent, isFalse);
        }
        await open.close();
        remote.slowSend = remote.slowReply = null;

        final again = await TalkingPage.open(t, remote, kept);
        await pass();
        const all = [typed, 'The river is wider.', 'Mara knew.'];
        for (final words in all) {
          expect(line(words), findsOneWidget, reason: words);
        }
        expect(remote.pages['p']!.blocks.map((block) => block.text), all);
        expect(again.writer.unsent, isFalse);
        await again.close();
        if (!held.isCompleted) held.complete();
        await t.pump(const Duration(seconds: 1));
        expect(remote.pages['p']!.blocks.map((block) => block.text), all);
      });
    }
  }
}
