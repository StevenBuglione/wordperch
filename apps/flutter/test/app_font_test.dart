import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/chats/line.dart';
import 'package:wordperch_playground/reader/composer/draft_words.dart';
import 'package:wordperch_playground/reader/study/surface.dart';

import 'support/phone_tour.dart';

const phone = Size(402, 874);

String? _familyAt(WidgetTester tester, Finder words) =>
    tester.widget<RichText>(words.first).text.style?.fontFamily;

Finder _drawn(String words) => find.byWidgetPredicate(
  (widget) => widget is RichText && widget.text.toPlainText().startsWith(words),
);

List<String> _bookWords(WidgetTester tester) {
  final found = <String>[];
  for (final line in tester.widgetList<RichText>(find.byType(RichText))) {
    final cover = find.ancestor(
      of: find.byWidget(line),
      matching: find.byType(PlainCover),
    );
    if (cover.evaluate().isNotEmpty) continue;
    line.text.visitChildren((span) {
      if (span is TextSpan &&
          span.style?.fontFamily == 'Newsreader' &&
          (span.text?.isNotEmpty ?? false)) {
        found.add(span.text!);
      }
      return true;
    });
  }
  return found;
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('what was said last in a chat is in the app’s font', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: phone, (tour) async {
      await tour.visit(const ['chats']);
      expect(find.byType(ChatLine), findsWidgets);
      final said = find.descendant(
        of: find.byWidgetPredicate((w) => w is FoundWords || w is DraftWords),
        matching: find.byType(RichText),
      );
      expect(said, findsWidgets);
      for (var i = 0; i < said.evaluate().length; i++) {
        expect(_familyAt(tester, said.at(i)), 'Inter');
      }
    });
  });

  Future<void> study(PhoneTour tour, String mode) async {
    await tour.show(
      Scaffold(
        body: SingleChildScrollView(
          child: StudySurface(tour.session, tour.book.id, tour.book.title, {
            'mode': mode,
            'choice': 'source',
            if (mode == 'quiz') 'count': 3 else 'depth': 'standard',
          }, onClose: () {}),
        ),
      ),
    );
    await tour.settle(40);
  }

  testWidgets('a quiz asks and answers in the app’s font', (tester) async {
    await PhoneTour.run(tester, screen: phone, state: 'standard', (tour) async {
      await study(tour, 'quiz');
      expect(_familyAt(tester, _drawn('What is Mara tracing')), 'Inter');
      expect(_familyAt(tester, _drawn('Tide lines')), 'Inter');
      expect(_bookWords(tester), isEmpty);
    });
  });

  testWidgets('words from the book keep the book’s font in a recap', (
    tester,
  ) async {
    tester.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(tester.platformDispatcher.clearAccessibilityFeaturesTestValue);
    await PhoneTour.run(tester, screen: phone, state: 'standard', (tour) async {
      await study(tour, 'recap');
      final begin = find.text('Recap').last;
      await tester.ensureVisible(begin);
      await tester.tap(begin);
      await tour.settle(40);
      expect(_bookWords(tester), isNotEmpty);
    });
  });
}
