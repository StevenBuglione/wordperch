import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/admin/fixed_sheet.dart';
import 'package:wordperch_playground/reader/intelligence/connect_sheet.dart';

import 'support/phone_tour.dart';
import 'support/plugin_pages.dart';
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
    expect(find.text('Turn on'), findsNWidgets(2));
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
    expect(find.textContaining('Kavita is turned off'), findsOneWidget);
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
    expect(find.textContaining('It isn’t on this server now'), findsOneWidget);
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
  }, replies: () => {'GET admin/marketplace': pluginsRestored});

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
    replies: () => {'GET admin/marketplace': pluginWaiting},
  );

  visit('a plugin with a newer version is updated, turned off or removed', (
    tour,
    photograph,
  ) async {
    await tour.visit(['admin', 'plugins']);
    await photograph('21-update-list');
    await tour.tap('Kavita');
    await photograph('22-update-page');
    await _show(tour, 'Remove');
    expect(find.text('Turn off'), findsOneWidget);
    await photograph('23-update-page-end');
    await tour.tap('Remove');
    await photograph('24-update-remove');
  }, replies: () => {'GET admin/marketplace': pluginUpdate});

  testWidgets('a sign-in that is open when the app goes away stops asking', (
    tester,
  ) async {
    final asked = <String>[];
    await PhoneTour.run(
      tester,
      (tour) async {
        await tour.visit(['admin', 'plugins']);
        await tour.tap('ChatGPT');
        await _show(tour, 'Sign in');
        await tour.tap('Sign in');
        expect(find.byType(ConnectSheet), findsOneWidget);
        await tour.settle(60);
        expect(asked, isNotEmpty);
      },
      screen: const Size(402, 874),
      replies: {
        '*': (http.BaseRequest request) {
          if (request.url.path.contains('/sign-in/')) asked.add(request.method);
          return null;
        },
      },
    );
    final before = asked.length;
    await tester.pump(const Duration(seconds: 30));
    expect(asked, hasLength(before));
  });
}
