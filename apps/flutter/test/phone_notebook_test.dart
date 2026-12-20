import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/note_list.dart';
import 'package:wordperch_playground/reader/phone_bar.dart';
import 'package:wordperch_playground/ui/press.dart';

import 'library_test.dart' show click;
import 'note_proposal_test.dart' show storm, lamp;
import 'reader_language_test.dart' show stored;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

Future<void> openNotebook(WidgetTester t, Display d) async {
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = Size(d.w, d.h);
  t.view.padding = FakeViewPadding(
    top: d.top,
    bottom: d.bottom,
    left: d.side,
    right: d.side,
  );
  addTearDown(t.view.reset);
  final style = await stored({'welcomed': '1'});
  addTearDown(style.dispose);
  await t.pumpWidget(
    ReaderApplication(
      fixture(
        entries: [
          {...storm, 'createdAt': 100},
          {...lamp, 'createdAt': 80},
          {...lamp, 'createdAt': 60, 'id': 'c', 'title': 'Old note'}
            ..remove('revision'),
        ],
      ),
      style: style,
    ),
  );
  await t.pumpAndSettle();
  await click(t, 'Notebook');
}

void main() {
  const first = 'Chapter 2 The Keeper';
  const tools = 'Notebook tools';
  const search = 'Search notes, books or #tags';
  for (final d in [Display.phone, Display.small, Display.landscape]) {
    testWidgets('${d.name} last note clears the floating bar', (t) async {
      await openNotebook(t, d);
      final list = find.descendant(
        of: find.byType(NoteList),
        matching: find.byType(ListView),
      );
      expect(t.getBottomLeft(list).dy, d.h);
      await t.drag(list, const Offset(0, -580));
      await t.pumpAndSettle();
      expect(
        t.getBottomLeft(button('Old note The Keeper')).dy,
        lessThan(t.getTopLeft(find.byType(PhoneBar)).dy),
      );
      await t.pumpWidget(const SizedBox.shrink());
    });
    testWidgets(
      '${d.name} long press selects a note in place and back restores the list',
      (t) async {
        await openNotebook(t, d);
        final row = button(first);
        final origin = t.getRect(row);
        expect(
          t.getSize(button('Highlights')).shortestSide,
          greaterThanOrEqualTo(44),
        );
        expect(
          t.getSize(button('New note')).shortestSide,
          greaterThanOrEqualTo(44),
        );
        final old = find.byWidgetPredicate(
          (w) => w is Press && w.name == 'Old note The Keeper',
        );
        if (d == Display.phone) {
          expect(t.widget<Press>(old).onLongPress, isNull);
        }
        await t.longPress(row);
        await t.pumpAndSettle();
        expect(t.getRect(row), origin);
        expect(button('Suggest for 1'), findsOneWidget);
        expect(button('Edit note'), findsNothing);
        final end = t.getRect(button('Stop selecting'));
        await click(t, first);
        expect(t.getRect(button('Stop selecting')), end);
        expect(button('Suggest for 1'), findsNothing);
        await t.binding.handlePopRoute();
        await t.pumpAndSettle();
        expect(t.getRect(row), origin);
        expect(find.text('Recent Notes'), findsOneWidget);
        await t.pumpWidget(const SizedBox.shrink());
      },
    );
    testWidgets(
      '${d.name} cancel search and back restore recent notes without leaving Notebook',
      (t) async {
        await openNotebook(t, d);
        for (final system in [false, true]) {
          await click(t, search);
          final field = find.byType(TextField);
          await t.enterText(field, 'no lamp in this phrase');
          await t.pumpAndSettle();
          expect(button(first), findsNothing);
          if (system) {
            await t.binding.handlePopRoute();
            await t.pumpAndSettle();
          } else {
            await click(t, 'Cancel');
          }
          expect(find.text('Recent Notes'), findsOneWidget);
          expect(button(first), findsOneWidget);
        }
        await t.pumpWidget(const SizedBox.shrink());
      },
    );
  }
  testWidgets(
    'phone tools can be dismissed before opening and compact changes recent rows',
    (t) async {
      await openNotebook(t, Display.phone);
      final full = t.getSize(find.byType(NoteCover).first);
      await t.tap(button(tools));
      await t.pump();
      await t.pump(const Duration(milliseconds: 65));
      await t.tapAt(const Offset(20, 350));
      await t.pumpAndSettle();
      expect(button('Select notes'), findsNothing);
      await click(t, tools);
      await click(t, 'Compact');
      expect(
        t.getSize(find.byType(NoteCover).first).height,
        lessThan(full.height),
      );
      await t.pumpWidget(const SizedBox.shrink());
    },
  );
  testWidgets('large text tools remain reachable with motion disabled', (
    t,
  ) async {
    t.platformDispatcher.textScaleFactorTestValue = 2;
    t.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(t.platformDispatcher.clearAccessibilityFeaturesTestValue);
    addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
    await openNotebook(t, Display.small);
    await t.tap(button(tools));
    await t.pump();
    await t.pump();
    expect(button('Select notes').hitTestable(), findsOneWidget);
    await click(t, 'Compact');
    await t.pumpWidget(const SizedBox.shrink());
  });
}
