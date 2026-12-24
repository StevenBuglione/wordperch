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

Map<String, Object?> _gone(
  String id,
  String name,
  String icon,
  String state,
  String problem,
) => {
  'id': id,
  'name': name,
  'icon': icon,
  'category': id == 'home.lab' ? 'OTHER' : 'LIBRARIES',
  'summary': '',
  'maker': id == 'home.lab' ? '' : 'WordPerch',
  'version': id == 'home.lab' ? '' : '1.0.0',
  'size': 0,
  'gets': <String>[],
  'know': <String>[],
  'sees': <String>[],
  'keeps': true,
  'missing': true,
  'permissions': <String>[],
  'reviewed': true,
  'state': state,
  'problem': problem,
  'asks': <String>[],
};

final _restored = {
  'items': [
    _gone(
      'wordperch-kavita',
      'Kavita',
      'kavita',
      'GET',
      'Install it to use it again. Its settings are still here.',
    ),
    _gone(
      'home.lab',
      'Home Lab',
      'plugin',
      'UNAVAILABLE',
      'This copy of WordPerch doesn’t include it. Add its file under Custom '
          'plugins. Its settings are still here.',
    ),
  ],
  'unread': <Object>[],
};

final _waiting = {
  'items': [
    {
      'id': 'openlibrary',
      'name': 'Open Library',
      'icon': 'plugin',
      'category': 'BOOK_DETAILS',
      'summary': 'Finds publication years, subjects and page counts',
      'maker': 'WordPerch',
      'version': '2.0.1',
      'installed': '2.0.1',
      'size': 180000,
      'gets': ['Years, subjects and page counts for your books'],
      'know': <String>[],
      'sees': ['The titles and authors of your books'],
      'permissions': ['library:read', 'network:openlibrary.org', 'storage'],
      'reviewed': true,
      'state': 'NEEDS_APPROVAL',
      'asks': ['Keep its own data on your server'],
    },
  ],
  'unread': <Object>[],
};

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
    Future<void> Function(PhoneTour tour, _Photograph photograph) body, {
    Map<String, Object> Function()? replies,
  }) {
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
          replies: replies?.call() ?? const {},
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

  visit('a restored server says which plugins it needs and how to get them', (
    tour,
    photograph,
  ) async {
    await tour.visit(['admin', 'plugins']);
    expect(find.text('On before, not on this server now'), findsOneWidget);
    expect(find.textContaining('Install it to use it again'), findsOneWidget);
    expect(find.textContaining('Add its file under Custom'), findsOneWidget);
    await photograph('15-missing');
    await tour.tap('Kavita');
    await _show(tour, 'Install');
    expect(find.text('Custom plugins'), findsNothing);
    await photograph('16-missing-kavita');

    await tour.visit(['admin', 'plugins']);
    await _show(tour, 'Home Lab');
    await tour.tap('Home Lab');
    await _show(tour, 'Custom plugins');
    expect(find.text('Install'), findsNothing);
    expect(find.textContaining('Plugin by'), findsNothing);
    await photograph('17-missing-own-file');
    await _show(tour, 'Remove');
    await tour.tap('Remove');
    expect(find.text('Remove and keep its data'), findsOneWidget);
    expect(find.text('Remove and delete its data'), findsOneWidget);
    await photograph('18-missing-remove');
  }, replies: () => {'GET admin/marketplace': _restored});

  visit(
    'a plugin that waits for approval is reviewed and allowed in one place',
    (tour, photograph) async {
      await tour.visit(['admin', 'plugins']);
      expect(find.textContaining('Needs your OK'), findsOneWidget);
      await photograph('19-waiting');
      await tour.tap('Open Library');
      expect(find.textContaining('off until you allow'), findsOneWidget);
      expect(find.text('It asks to'), findsOneWidget);
      expect(find.text('Keep its own data on your server'), findsOneWidget);
      await _show(tour, 'Allow');
      expect(find.text('Allow'), findsOneWidget);
      expect(find.text('Turn off'), findsNothing);
      await photograph('20-waiting-review');
    },
    replies: () => {'GET admin/marketplace': _waiting},
  );
}
