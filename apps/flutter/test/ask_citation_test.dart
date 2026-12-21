import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';
import 'package:wordperch_playground/experiments/app/navigation.dart';
import 'package:wordperch_playground/experiments/app/route_host.dart';
import 'package:wordperch_playground/experiments/books.dart';
import 'package:wordperch_playground/experiments/features/ask/citation.dart';
import 'package:wordperch_playground/presets.dart';

import 'library_test.dart' show click;
import 'review_test.dart' show button, checkpoint;

void main() {
  testWidgets('private TV preview has to be reviewed again after editing', (
    t,
  ) async {
    await checkpoint(t, Display.phone, 'ask-34');
    final nav = t.element(find.byType(RouteHost)).read<AppNavigation>();
    final turn = nav.messages!.latest;
    expect(find.text(question), findsOneWidget);
    expect(button('Talk instead'), findsOneWidget);
    await click(t, 'Edit question');
    await t.enterText(find.byType(TextField), 'Where did Jory wait?');
    await t.pumpAndSettle();
    expect(button('Send to TV'), findsNothing);
    expect(nav.messages!.latest, same(turn));
    await click(t, 'Preview on phone');
    expect(find.text('Where did Jory wait?'), findsOneWidget);
    expect(nav.messages!.latest, same(turn));
    await click(t, 'Send to TV');
    expect(nav.messages!.latest!.prompt, 'Where did Jory wait?');
  });

  testWidgets(
    'phone consent exposes the book and keeps the full passage private',
    (t) async {
      await checkpoint(t, Display.phone, 'ask-33');
      expect(find.text('Through Chapter 7'), findsOneWidget);
      expect(find.byType(TextField), findsNothing);
      await click(t, 'Connect to TV');
      await click(t, 'Check passage privately');
      expect(find.text(quote), findsOneWidget);
      expect(button('Send to TV'), findsNothing);
      await click(t, 'Return to remote');
      expect(find.byType(TextField), findsOneWidget);
    },
  );
  for (final d in [
    Display.phone,
    Display.small,
    Display.compact,
    Display.pad,
    Display.mini,
  ]) {
    testWidgets('${d.name} quiz stays visible above the composer', (t) async {
      await checkpoint(t, d, 'ask-21');
      expect(button('Quiz me').hitTestable(), findsOneWidget);
      expect(
        t.getBottomLeft(button('Quiz me')).dy,
        lessThanOrEqualTo(t.getTopLeft(find.byType(TextField)).dy),
      );
      await click(t, 'Quiz me');
      expect(
        find.text('Which book explains why the water level changes?'),
        findsOneWidget,
      );
    });
  }

  testWidgets(
    'comparing books opens the map passage without disturbing the selected source',
    (t) async {
      await checkpoint(t, Display.tablet, 'ask-22');
      final nav = t.element(find.byType(RouteHost)).read<AppNavigation>();
      expect(nav.data.scope.tides, isTrue);
      await click(t, 'Chapter 2 · The map');
      expect(find.text(Citation.map.mark), findsOneWidget);
      await click(t, 'Open in reader');
      expect(find.text('CHAPTER 2'), findsOneWidget);
      await click(t, 'Return to chat');
      expect(nav.data.scope.tides, isTrue);
      expect(nav.messages!.latest!.event, 1);
      expect(
        find.text(
          '“As the Moon pulls on the ocean, the level of the water changes.”',
        ),
        findsOneWidget,
      );
    },
  );
  for (final d in Display.values) {
    testWidgets(
      '${d.name} follows the gate citation and returns to the same conversation',
      (t) async {
        await checkpoint(t, d, 'ask-07');
        expect(find.text(quote), findsOneWidget);
        expect(find.text(Citation.gate.after), findsOneWidget);
        final nav = t.element(find.byType(RouteHost)).read<AppNavigation>();
        final before = nav.data.reading.at(0);
        final turn = nav.messages!.latest;
        if (d.couch) {
          expect(button('Open in reader'), findsNothing);
          await click(t, 'Return to conversation');
        } else {
          if (d.wide) {
            expect(t.getCenter(find.text(quote)).dx, greaterThan(d.w * .6));
            expect(t.getCenter(find.text(reply)).dx, lessThan(d.w * .5));
          } else {
            expect(
              find.byType(d.split || d.short ? Dialog : BottomSheet),
              findsOneWidget,
            );
          }
          await click(t, 'Open in reader');
          expect(find.byType(CitationReader), findsOneWidget);
          expect(find.text('CHAPTER 6'), findsOneWidget);
          await click(t, 'Return to chat');
        }
        expect(find.text(reply), findsOneWidget);
        expect(nav.messages!.latest, same(turn));
        expect(nav.data.reading.at(0), before);
        expect(find.byType(CitationText), findsNothing);
      },
    );
  }

  testWidgets('web escape closes only the passage and keeps the reply draft', (
    t,
  ) async {
    await checkpoint(t, Display.web, 'ask-06');
    await t.enterText(find.byType(TextField), 'Waiting for Jory');
    await t.pumpAndSettle();
    await click(t, 'Chapter 6  ·  The river gate');
    expect(find.text(quote), findsOneWidget);
    await t.sendKeyEvent(LogicalKeyboardKey.escape);
    await t.pumpAndSettle();
    expect(find.byType(CitationText), findsNothing);
    expect(find.text('Waiting for Jory'), findsOneWidget);
    expect(find.text(reply), findsOneWidget);
  });
}
