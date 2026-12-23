import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/diagnostics/last_run.dart';
import 'package:wordperch_playground/data/diagnostics/reports.dart';
import 'package:wordperch_playground/data/diagnostics/store.dart';
import 'package:wordperch_playground/reader/settings/phone_switch.dart';

import 'support/phone_tour.dart';
import 'support/steady_binding.dart';

class _Phone implements DeviceSystem {
  @override
  String get platform => 'ios';
  @override
  Future<LastRun?> lastRun() async => null;
  @override
  Future<void> taken(int count) async {}
  @override
  void watch(void Function() more) {}
}

final _pictures = Platform.environment['PAGE_PICTURES'];

const _looks = [
  (name: 'dark', appearance: 'DARK', scale: 1.0),
  (name: 'light', appearance: 'PAPER', scale: 1.0),
  (name: 'large', appearance: 'DARK', scale: 2.0),
];

final _mark = find.bySemanticsLabel('Development mode is on');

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
    Future<void> Function(
      PhoneTour tour,
      Future<void> Function(String moment) photograph,
    )
    body, {
    Map<String, Object> replies = const {},
  }) {
    for (final look in _looks) {
      testWidgets('$name, ${look.name}', (tester) async {
        final reports = DeviceReports(
          store: MemoryReports(),
          system: _Phone(),
          version: '1.0',
        );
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
          replies: replies,
          reports: reports,
        );
        reports.dispose();
      });
    }
  }

  visit('a reader turns development mode on and off again', (
    tour,
    photograph,
  ) async {
    bool on() =>
        tour.tester.widget<PhoneSwitch>(find.byType(PhoneSwitch)).value;
    await tour.visit(['settings']);
    await tour.tap('Help');
    expect(on(), isFalse);
    expect(_mark, findsNothing);
    await photograph('1-help-off');
    await tour.tap('Development mode');
    expect(
      find.textContaining('Something secret you type into a chat may be kept'),
      findsOneWidget,
    );
    final screen = Offset.zero & tour.tester.view.physicalSize;
    final scale = tour.tester.view.devicePixelRatio;
    for (final choice in ['Turn On', 'Cancel']) {
      final box = tour.tester.getRect(find.text(choice));
      expect(box.top, greaterThan(0));
      expect(box.bottom, lessThanOrEqualTo(screen.height / scale));
    }
    final title = find.text('Turn on development mode?');
    expect(tour.tester.getRect(title).top, greaterThan(0));
    await photograph('2-turn-on');
    await tour.tap('Cancel');
    expect(on(), isFalse);
    await tour.tap('Development mode');
    await tour.tap('Turn On');
    expect(on(), isTrue);
    expect(_mark, findsOneWidget);
    expect(find.textContaining('On until tomorrow, '), findsOneWidget);
    expect(find.textContaining('A small purple mark shows'), findsOneWidget);
    await photograph('3-help-on');
    await tour.tap('Save what was recorded');
    await photograph('4-save');
    await tour.tap('Cancel');
    await tour.tap('Development mode');
    await photograph('5-turn-off');
    await tour.tap('Turn Off and Delete');
    expect(on(), isFalse);
    expect(_mark, findsNothing);
  });

  visit('the mark stays off the page of a book', (tour, photograph) async {
    DeviceReports.of(tour.api)!.developing(on: true);
    await tour.settle();
    expect(_mark, findsOneWidget);
    await photograph('6-mark-home');
    await tour.visit(['reader', 'test']);
    expect(DeviceReports.of(tour.api)!.screen.value, 'reader');
    expect(_mark, findsNothing);
    await photograph('7-no-mark-reading');
  });

  visit('the owner sees problems as sentences', (tour, photograph) async {
    await tour.visit(['admin']);
    await photograph('8-your-server');
    await tour.tap('Problems');
    expect(find.text('The app closed unexpectedly'), findsOneWidget);
    for (final code in ['SIGABRT', 'slow', 'backup_no_space']) {
      expect(find.textContaining(code), findsNothing);
    }
    expect(find.text('Send a copy elsewhere'), findsNothing);
    await photograph('9-problems');
    String? copied;
    tour.tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      SystemChannels.platform,
      (call) async {
        if (call.method == 'Clipboard.setData') {
          copied = (call.arguments as Map)['text'] as String;
        }
        return null;
      },
    );
    await tour.tap('The app closed unexpectedly');
    expect(find.textContaining('SIGABRT'), findsOneWidget);
    await photograph('10-problem');
    await tour.tap('Copy');
    expect(copied, contains('device_crash · SIGABRT × 2'));
    expect(copied, contains('App: 0.1.0-204'));
    expect(copied, contains('A book was opened'));
    expect(copied, isNot(contains('Mae')));
    await tour.tester.scrollUntilVisible(
      find.text('A book was opened'),
      200,
      scrollable: find.byType(Scrollable).last,
    );
    await tour.settle();
    await photograph('11-problem-end');
    await tour.visit(['admin', 'problems']);
    await tour.tap('Delete all records');
    await photograph('12-delete-all');
    await tour.tester.tap(find.text('Delete all records').last);
    await tour.settle();
    expect(find.text('No problems recorded'), findsOneWidget);
  });

  visit('the owner sends a copy to a program they run', (
    tour,
    photograph,
  ) async {
    Future<void> show(String words) async {
      await tour.tester.scrollUntilVisible(
        find.text(words),
        200,
        scrollable: find.byType(Scrollable).last,
      );
      await tour.settle();
    }

    await tour.visit(['admin', 'advanced']);
    await show('Send a copy elsewhere');
    await photograph('14-advanced');
    await tour.tap('Send a copy elsewhere');
    await photograph('15-collector');
    await tour.tester.enterText(
      find.byKey(const ValueKey('address')),
      'https://records.example.com',
    );
    await tour.settle();
    await tour.tap('Save');
    expect(find.textContaining('Last sent'), findsOneWidget);
    await show('Stop sending');
    await photograph('16-collector-set');
    await tour.tap('Stop sending');
    expect(find.text('Stop sending'), findsNothing);
  });

  visit(
    'the owner sees that recording is paused',
    (tour, photograph) async {
      await tour.visit(['admin', 'problems']);
      expect(find.text('Recording is paused'), findsOneWidget);
      expect(find.text('Ada, Mae'), findsOneWidget);
      await photograph('17-paused');
    },
    replies: const {
      'admin/diagnostics': {
        'problems': <Object>[],
        'timings': <Object>[],
        'records': 0,
        'bytes': 0,
        'paused': true,
        'developmentReaders': ['Ada', 'Mae'],
      },
    },
  );
}
