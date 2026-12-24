import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/drop_split.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/corners/corners.dart';
import 'package:wordperch_playground/reader/corners/room.dart';
import 'package:wordperch_playground/reader/corners/view_button.dart';
import 'package:wordperch_playground/reader/listen_passage.dart';
import 'package:wordperch_playground/reader/passage_shade.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/ui/tones.dart';

import 'support/phone_tour.dart';

Future<void> _listening(
  WidgetTester tester,
  Future<void> Function(PhoneTour tour, Offset home) body,
) => PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
  final book = await tour.session.catalog.book('test');
  await tour.show(ReadingPage(tour.session, book, null));
  await tour.settle(40);
  final home = CornerRoom.of(
    tester.element(find.byType(ViewButton)),
  ).view.center;
  await tester.tapAt(home);
  await tour.settle(40);
  await tester.tapAt(DropSplit.middle(home, 1, 1));
  await tour.settle(80);
  await body(tour, home);
});

bool _split(WidgetTester tester) =>
    tester.state<ViewButtonState>(find.byType(ViewButton)).open;

bool _shown(WidgetTester tester) =>
    tester.widget<ReadingCorners>(find.byType(ReadingCorners)).shown;

void main() {
  testWidgets('Touching the cover closes the split and nothing else', (
    tester,
  ) async {
    await _listening(tester, (tour, home) async {
      await tester.tapAt(home);
      await tour.settle(40);
      expect(_split(tester), isTrue);
      await tester.tapAt(const Offset(201, 330));
      await tour.settle(40);
      expect(_split(tester), isFalse);
      expect(find.byType(ListenPassage), findsNothing);
      expect(_shown(tester), isTrue);
    });
  });

  testWidgets('A screen reader hears only the views while they are open', (
    tester,
  ) async {
    await _listening(tester, (tour, home) async {
      expect(find.semantics.byLabel('More'), findsOne);
      await tester.tapAt(home);
      await tour.settle(40);
      expect(find.semantics.byLabel('More'), findsNothing);
      expect(find.semantics.byLabel('Focus'), findsOne);
      expect(find.semantics.byLabel('Page'), findsOne);
      await tester.tapAt(home);
      await tour.settle(40);
      expect(find.semantics.byLabel('More'), findsOne);
    });
  });

  testWidgets('A tap on empty space hides the corners and brings them back', (
    tester,
  ) async {
    await _listening(tester, (tour, home) async {
      const empty = Offset(20, 300);
      await tester.tapAt(empty);
      await tour.settle(40);
      expect(_shown(tester), isFalse);
      await tester.tapAt(empty);
      await tour.settle(40);
      expect(_shown(tester), isTrue);
    });
  });

  testWidgets('The glow is shaded only while the words are up', (tester) async {
    await _listening(tester, (tour, home) async {
      double shade() => tester
          .widget<AnimatedOpacity>(
            find.descendant(
              of: find.byType(PassageShade),
              matching: find.byType(AnimatedOpacity),
            ),
          )
          .opacity;
      expect(shade(), 0);
      await _words(tour);
      expect(shade(), 1);
    });
  });

  for (final tones in [Tones.paper, Tones.phoneDark]) {
    testWidgets('The words can be read on ${tones.name}', (tester) async {
      await _listening(tester, (tour, home) async {
        final player = tester.widget<ListenPassage>(await _words(tour)).player;
        await tour.show(ToneScope(tones, child: ListenPassage(player, false)));
        await tour.settle(4);
        for (final ink in _inks(tester)) {
          expect(_contrast(ink, tones.canvas), greaterThan(4.5));
        }
      });
    });
  }
}

Future<Finder> _words(PhoneTour tour) async {
  await tour.tester.tap(find.byType(BookCover).first);
  await tour.settle(60);
  return find.byType(ListenPassage);
}

Set<Color> _inks(WidgetTester tester) {
  final inks = <Color>{};
  final lines = tester.widgetList<RichText>(
    find.descendant(
      of: find.byType(ListenPassage),
      matching: find.byType(RichText),
    ),
  );
  void add(InlineSpan span) {
    final color = span.style?.color;
    if (color != null && color.a == 1) inks.add(color);
    if (span is TextSpan) span.children?.forEach(add);
  }

  for (final line in lines) {
    add(line.text);
  }
  expect(inks, isNotEmpty);
  return inks;
}

double _contrast(Color a, Color b) {
  final one = a.computeLuminance() + .05, two = b.computeLuminance() + .05;
  return one > two ? one / two : two / one;
}
