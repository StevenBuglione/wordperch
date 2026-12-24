import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:uuid/uuid.dart';
import 'package:wordperch_playground/data/catch_ups.dart';
import 'package:wordperch_playground/data/discovery.dart';
import 'package:wordperch_playground/domain/catch_up.dart';
import 'package:wordperch_playground/domain/returning.dart';
import 'package:wordperch_playground/reader/returning/home_card.dart';
import 'package:wordperch_playground/reader/returning/stop_mark.dart';
import 'package:wordperch_playground/studio/library.dart';
import 'package:wordperch_playground/ui/catch_up/leaf.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  test('the server’s page keeps every line with its passage', () async {
    final library = StudioLibrary('returning');
    final server = ServerCatchUps(library.open(tv: false), 'ann');
    final now = DateTime.now();
    final first = await server.look('test');
    expect(first.sizeAt(now), CatchUpSize.leaf);
    expect(first.answer, CatchUpAnswer.unasked);
    expect(first.story.written, isFalse);
    expect(first.story.lastLines!.words, startsWith('Only the river'));
    expect(library.returns!.asked, isEmpty);

    final pages = await server.ask('test', const Uuid().v4()).toList();
    expect(
      [for (final page in pages) page.answer],
      [CatchUpAnswer.making, CatchUpAnswer.ready],
    );
    final story = pages.last.story, novel = library.novel!;
    expect(story.now!.words, startsWith('Mara is home'));
    for (final item in [
      story.now!,
      ...story.open,
      ...story.present,
      ...story.path,
    ]) {
      final BookLine(:words, :href, :start, :end) = item.from;
      final text = novel.text(novel.titles['abcdefghi'.indexOf(href)]);
      expect(text.substring(start, end), words);
    }
  });

  test('Home says where the reader stopped without asking', () async {
    final library = StudioLibrary('returning');
    final home = await Discovery.load(library.open(tv: false));
    expect(home.returning!.stopped.chapter, 8);
    expect(home.returning!.showsAt(DateTime.now()), isTrue);
    expect(library.returns!.asked, isEmpty);
  });

  testWidgets('from Home to the loose page and on', (tester) async {
    await PhoneTour.run(
      tester,
      screen: const Size(402, 874),
      state: 'returning',
      (tour) async {
        await tour.settle(30);
        final asked = tour.library.returns!.asked;
        await tester.scrollUntilVisible(find.byType(ReturnCard), 200);
        await Scrollable.ensureVisible(
          tester.element(find.byType(ReturnCard)),
          alignment: .5,
        );
        await tour.settle(20);
        expect(find.text('You stopped in Chapter 8'), findsOneWidget);
        expect(asked, isEmpty);
        await tester.tap(find.text('Six weeks ago'));
        await tour.settle(90);
        expect(find.byType(CatchUpLeaf), findsOneWidget);
        expect(asked, hasLength(1));
        expect(Uuid.isValidUUID(fromString: asked.single), isTrue);
        expect(find.text('Still open'), findsOneWidget);
        await tour.tap('Read on');
        await tour.settle(60);
        expect(find.byType(CatchUpLeaf), findsNothing);
        expect(find.byType(StopMark), findsOneWidget);
      },
    );
  });
}
