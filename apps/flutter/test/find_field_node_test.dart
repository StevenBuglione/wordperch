import 'dart:ui';

import 'package:flutter/semantics.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/note_browser.dart';
import 'package:wordperch_playground/reader/wide/find_field.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

SemanticsNode _node(WidgetTester tester) => find.semantics
    .byFlag(SemanticsFlag.isTextField)
    .evaluate()
    .singleWhere((one) => one.flagsCollection.isFocused == Tristate.isTrue);

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (place, screen, field) in [
    ('library', const Size(1440, 900), find.byType(FindField)),
    ('chats', const Size(1440, 900), find.byType(FindField)),
    ('search', const Size(1440, 900), find.byType(TextField)),
    ('search', const Size(402, 874), find.byType(TextField)),
  ]) {
    testWidgets('the field in $place at ${screen.width} stays the same field '
        'for a screen reader after the first letter', (tester) async {
      final server = FrontServer([
        for (var i = 1; i <= 12; i++) FrontServer.book(i),
      ]);
      await PhoneTour.run(tester, screen: screen, replies: {'*': server.call}, (
        tour,
      ) async {
        await tour.visit([place]);
        await tour.settle(20);
        await tester.tap(field.hitTestable().first);
        await tour.settle();
        final before = _node(tester).id;
        tester.testTextInput.enterText('t');
        await tour.settle();
        expect(_node(tester).value, 't');
        expect(_node(tester).id, before);
        expect(_node(tester).label, isNotEmpty);
      });
    });
  }

  for (final screen in const [Size(402, 874), Size(1194, 834)]) {
    testWidgets('the field over all notes keeps its name at ${screen.width}', (
      tester,
    ) async {
      await PhoneTour.run(tester, screen: screen, (tour) async {
        await tour.visit(['notebook']);
        await tour.settle(40);
        await tour.tap('All highlights and notes');
        await tour.settle(20);
        await tour.tap('Search notes, books or #tags');
        await tour.settle(20);
        await tester.tap(
          find
              .descendant(
                of: find.byType(NoteSearch),
                matching: find.byType(TextField),
              )
              .hitTestable(),
        );
        await tour.settle();
        final before = _node(tester).id;
        tester.testTextInput.enterText('t');
        await tour.settle();
        expect(_node(tester).value, 't');
        expect(_node(tester).id, before);
        expect(_node(tester).label, 'Search notes');
      });
    });
  }
}
