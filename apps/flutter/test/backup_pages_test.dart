import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/admin/fixed_sheet.dart';
import 'package:wordperch_playground/reader/settings/phone_rows.dart';

import 'support/backup_pages.dart';
import 'support/phone_tour.dart';
import 'support/steady_binding.dart';

final _pictures = Platform.environment['PAGE_PICTURES'];

const _looks = [
  (name: 'dark', appearance: 'DARK', scale: 1.0),
  (name: 'light', appearance: 'PAPER', scale: 1.0),
  (name: 'large', appearance: 'DARK', scale: 2.0),
];

const _decisions = {
  'Where copies go',
  'Backup copies set up again',
  'Restore from storage',
  'Recovery key',
  'Confirm the recovery key',
  'Restore a backup copy',
};

void _choicesStayInReach(WidgetTester tester) {
  final screen = tester.view.physicalSize / tester.view.devicePixelRatio;
  Finder inSheet(Type kind) =>
      find.descendant(of: find.byType(FixedSheet), matching: find.byType(kind));
  final main = tester.getRect(inSheet(FilledButton));
  final second = tester.getRect(inSheet(TextButton));
  final words = tester.getRect(
    find.descendant(of: inSheet(TextButton), matching: find.byType(Text)),
  );
  expect(second.top, greaterThanOrEqualTo(main.bottom));
  expect(second.bottom, lessThanOrEqualTo(screen.height));
  expect(words.center.dx, moreOrLessEquals(screen.width / 2, epsilon: 1));
}

void _helpReadsLikeANote(WidgetTester tester) {
  for (final field in tester.widgetList<TextField>(find.byType(TextField))) {
    if (field.decoration?.helperText == null) continue;
    final style = field.decoration!.helperStyle!;
    expect(style.fontSize, PhoneType.note);
  }
}

void main() {
  SteadyTestBinding.ensureInitialized();
  setUpAll(() async {
    await PhoneTour.loadFonts();
    for (final family in ['CupertinoSystemText', 'CupertinoSystemDisplay']) {
      final font = FontLoader(family)
        ..addFont(rootBundle.load('assets/inter.ttf'));
      await font.load();
    }
  });

  for (final page in backupPages) {
    for (final look in _looks) {
      testWidgets('${page.name}, ${look.name}', (tester) async {
        await PhoneTour.run(
          tester,
          (tour) async {
            await page.open(tour);
            final decides = _decisions.contains(page.name);
            expect(find.byType(FixedSheet), decides ? findsOne : findsNothing);
            if (decides) _choicesStayInReach(tester);
            _helpReadsLikeANote(tester);
            if (_pictures == null) return;
            await tour.loadPictures();
            final name = page.name.toLowerCase().replaceAll(' ', '-');
            await tour.photograph('$_pictures/$name-${look.name}.png');
          },
          screen: const Size(402, 874),
          appearance: look.appearance,
          textScale: look.scale,
          replies: page.replies,
        );
      });
    }
  }
}
