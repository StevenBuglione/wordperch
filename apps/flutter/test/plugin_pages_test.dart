import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/admin/fixed_sheet.dart';

import 'support/phone_tour.dart';
import 'support/steady_binding.dart';

final _pictures = Platform.environment['PAGE_PICTURES'];

const _looks = [
  (name: 'dark', appearance: 'DARK', scale: 1.0),
  (name: 'light', appearance: 'PAPER', scale: 1.0),
  (name: 'large', appearance: 'DARK', scale: 2.0),
];

typedef _Photograph = Future<void> Function(String moment);

void _choicesStayInReach(WidgetTester tester) {
  final screen = tester.view.physicalSize / tester.view.devicePixelRatio;
  for (final kind in [FilledButton, TextButton]) {
    final button = find.descendant(
      of: find.byType(FixedSheet),
      matching: find.byType(kind),
    );
    final box = tester.getRect(button);
    expect(box.top, greaterThan(0));
    expect(box.bottom, lessThanOrEqualTo(screen.height));
  }
}

Future<void> _show(PhoneTour tour, String words) async {
  await tour.tester.scrollUntilVisible(
    find.text(words),
    200,
    scrollable: find.byType(Scrollable).last,
  );
  await tour.settle();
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

  void visit(
    String name,
    Future<void> Function(PhoneTour tour, _Photograph photograph) body,
  ) {
    for (final look in _looks) {
      testWidgets('$name, ${look.name}', (tester) async {
        await PhoneTour.run(
          tester,
          (tour) => body(tour, (moment) async {
            if (_pictures == null) return;
            await tour.loadPictures();
            await tour.photograph('$_pictures/$moment-${look.name}.png');
          }),
          screen: const Size(402, 874),
          appearance: look.appearance,
          textScale: look.scale,
        );
      });
    }
  }

  visit('S3 storage is installed where it is needed and managed as a plugin', (
    tour,
    photograph,
  ) async {
    await tour.visit(['admin', 'backups']);
    await photograph('1-copies-before');
    await tour.tap('Copy backups to storage');
    expect(find.text('Install S3 storage first'), findsOneWidget);
    expect(find.textContaining('Only your recovery key'), findsOneWidget);
    _choicesStayInReach(tour.tester);
    await photograph('2-copies-install');
    await tour.tap('Install and continue');
    expect(find.text('Install S3 storage first'), findsNothing);
    expect(find.byType(FixedSheet), findsOneWidget);
    await photograph('3-copies-details');
    await tour.tap('Cancel');

    await tour.visit(['admin', 'plugins']);
    await _show(tour, 'S3 storage');
    expect(find.text('Kavita'), findsOneWidget);
    await photograph('4-plugins');
    await tour.tap('S3 storage');
    await photograph('5-s3-page');
    await _show(tour, 'Remove');
    await photograph('6-s3-page-end');
    await tour.tap('Turn off');
    expect(find.text('Turn off S3 storage?'), findsOneWidget);
    expect(find.textContaining('New backups won’t be copied'), findsOneWidget);
    expect(find.textContaining('It stays installed'), findsOneWidget);
    await photograph('7-s3-turn-off');
    await tour.tester.tap(find.text('Turn off').last);
    await tour.settle();
    await _show(tour, 'Remove');
    expect(find.text('Turn on'), findsOneWidget);
    await tour.tap('Remove');
    expect(find.text('Remove S3 storage?'), findsOneWidget);
    expect(find.textContaining('already made stay where'), findsOneWidget);
    expect(find.text('Remove and delete its data'), findsNothing);
    expect(find.textContaining('off your server'), findsOneWidget);
    await photograph('8-s3-remove');
    await tour.tap('Cancel');

    await tour.visit(['admin', 'backups']);
    await photograph('9-copies-off');
  });

  visit('a Kavita library says its plugin is off and opens it again', (
    tour,
    photograph,
  ) async {
    await tour.visit(['admin', 'plugins']);
    await _show(tour, 'Kavita');
    await tour.tap('Kavita');
    await photograph('10-kavita-page');
    await _show(tour, 'Turn off');
    await tour.tap('Turn off');
    await photograph('11-kavita-turn-off');
    await tour.tester.tap(find.text('Turn off').last);
    await tour.settle();

    await tour.visit(['admin', 'libraries']);
    expect(find.textContaining('Kavita is turned off'), findsNWidgets(2));
    await photograph('12-library-off');
    await tour.tap('Turn on');
    expect(find.text('Turn on Kavita first'), findsOneWidget);
    _choicesStayInReach(tour.tester);
    await photograph('13-library-turn-on');
    await tour.tap('Turn on and continue');
    expect(find.text('Turn on'), findsNothing);
    await photograph('14-library-back');
  });
}
