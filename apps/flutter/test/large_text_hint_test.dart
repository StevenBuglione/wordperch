import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/devices/connect_tv.dart';
import 'package:wordperch_playground/reader/settings/form_sheet.dart';
import 'package:wordperch_playground/ui/hint_ink.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> hinted(
    WidgetTester tester,
    String words,
    Widget Function(PhoneTour tour) page,
  ) async {
    for (final scale in [1.7, 3.12]) {
      await PhoneTour.run(
        tester,
        screen: const Size(402, 874),
        textScale: scale,
        (tour) async {
          await tour.show(page(tour));
          final hint = tester.renderObject<RenderParagraph>(
            find.descendant(
              of: find.text(words),
              matching: find.byType(RichText),
            ),
          );
          final ink = hintInk(tester.element(find.text(words)));
          expect(hint.text.style!.color, ink, reason: '$words at $scale');
        },
      );
    }
  }

  testWidgets(
    'a code for the TV is asked for in the hint colour',
    (tester) => hinted(
      tester,
      'Code on your TV',
      (tour) => ConnectTvPage(tour.session.api),
    ),
  );

  testWidgets(
    'a form field asks in the hint colour',
    (tester) => hinted(
      tester,
      'What to look for',
      (_) => Builder(
        builder: (context) => Material(
          child: TextField(
            decoration: preferenceInput(context, 'What to look for'),
          ),
        ),
      ),
    ),
  );
}
