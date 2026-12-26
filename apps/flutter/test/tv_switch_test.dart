import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/native/installation.dart';
import 'package:wordperch_playground/native_main.dart';
import 'package:wordperch_playground/reader/device_style.dart';

import 'support/couch.dart';
import 'support/tv_household.dart';

void main() {
  const channel = MethodChannel('wordperch/people-test');
  setUp(
    () => TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(
          channel,
          (call) async => call.method == 'finishImport' ? true : {'tv': true},
        ),
  );

  Future<void> evening(
    WidgetTester tester,
    TvHousehold house,
    Shelf vault,
    Future<void> Function(Couch couch, Map<String, String> kept) body, {
    double textScale = 1,
  }) async {
    Couch.screen(tester);
    tester.platformDispatcher.textScaleFactorTestValue = textScale;
    addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
    vault.values['last-server'] = '${TvHousehold.server}';
    final values = {'ui.language': 'en', 'welcomed': '1', 'mode': 'DARK'};
    await DeviceStorage(values).isolate(() async {
      await tester.pumpWidget(
        NativeReader(
          style: DeviceStyle(await ReadingSettings.open(null)),
          installations: Installations(vault, channel: channel),
          transport: () => house.client,
        ),
      );
      final couch = Couch(tester);
      await couch.settle(30);
      try {
        await body(couch, values);
      } finally {
        await tester.pumpWidget(const SizedBox());
        await tester.pump(const Duration(seconds: 61));
      }
    });
  }

  Finder names(String person) =>
      find.textContaining('$person: ', skipOffstage: false, findRichText: true);

  void plain(WidgetTester tester) {
    final lines = tester.widgetList<RichText>(find.byType(RichText));
    expect(lines, isNotEmpty);
    for (final line in lines) {
      line.text.visitChildren((span) {
        expect(
          span.style?.decoration ?? TextDecoration.none,
          TextDecoration.none,
          reason: span.toPlainText(),
        );
        return true;
      });
    }
  }

  Future<void> openPeople(Couch couch) async {
    await couch.back();
    await couch.press(Remote.arrowUp, 9);
    expect(couch.focused, contains('Who’s reading?'));
    await couch.press(Remote.select);
    await couch.settle();
  }

  testWidgets('a second person joins, and four presses change who reads', (
    tester,
  ) async {
    final alex = Member('a', 'Alex'), sam = Member('s', 'Sam');
    final house = TvHousehold([alex]);
    final vault = Shelf()
      ..values['${TvHousehold.server}'] = TvHousehold.cookie(alex);
    await evening(tester, house, vault, (couch, kept) async {
      expect(names('Alex'), findsWidgets);
      await openPeople(couch);
      expect(couch.focused, 'Alex, reading now');
      await couch.press(Remote.arrowDown);
      expect(couch.focused, 'Someone else');
      await couch.press(Remote.select);
      await couch.settle(20);
      expect(find.text('Back to Alex'), findsOneWidget);
      expect(names('Alex'), findsNothing);
      house.pairs = sam;
      await couch.settle(40);
      expect(names('Sam'), findsWidgets);
      expect(names('Alex'), findsNothing);
      expect(house.log, contains('Alex left'));

      await openPeople(couch);
      expect(couch.focused, 'Alex');
      await couch.press(Remote.select);
      await couch.settle(30);
      expect(names('Alex'), findsWidgets);
      expect(names('Sam'), findsNothing);
    });
  });

  testWidgets('nothing of Alex can be read after the switch to Sam', (
    tester,
  ) async {
    final alex = Member('a', 'Alex'), sam = Member('s', 'Sam');
    final house = TvHousehold([alex]);
    final vault = Shelf()
      ..values['${TvHousehold.server}'] = TvHousehold.cookie(alex);
    await evening(tester, house, vault, (couch, kept) async {
      await openPeople(couch);
      await couch.press(Remote.arrowDown);
      await couch.press(Remote.select);
      house.pairs = sam;
      await couch.settle(50);
      expect(names('Sam'), findsWidgets);

      expect(find.textContaining('Alex', skipOffstage: false), findsNothing);
      for (final label in [
        for (final one
            in find.byType(Semantics, skipOffstage: false).evaluate())
          ?(one.widget as Semantics).properties.label,
      ]) {
        expect(label, isNot(contains('Alex')));
      }
      expect(kept.values.where((v) => v.contains('Alex')), isEmpty);
      final asked = alex.seen.length;
      final pictures = PaintingBinding.instance.imageCache.liveImageCount;
      for (var i = 0; i < 40; i++) {
        await tester.pump(const Duration(seconds: 1));
      }
      expect(alex.seen, hasLength(asked), reason: 'nobody asks for Alex now');
      expect(pictures, lessThan(200));
    });
  });

  testWidgets('what was still on its way for Alex never reaches Sam', (
    tester,
  ) async {
    final alex = Member('a', 'Alex'), sam = Member('s', 'Sam');
    final house = TvHousehold([alex]);
    final vault = Shelf()
      ..values['${TvHousehold.server}'] = TvHousehold.cookie(alex);
    await evening(tester, house, vault, (couch, kept) async {
      await openPeople(couch);
      await couch.press(Remote.arrowDown);
      await couch.press(Remote.select);
      house.pairs = sam;
      await couch.settle(50);
      await openPeople(couch);
      await couch.press(Remote.select);
      await couch.settle(30);
      final way = alex.holds = Completer<void>();
      await couch.back();
      await couch.along(Remote.arrowDown, 'Library');
      await couch.press(Remote.select);
      await couch.settle(10);
      expect(alex.held, isPositive);
      await openPeople(couch);
      await couch.press(Remote.select);
      await couch.settle(30);
      expect(names('Sam'), findsWidgets);
      final stored = {...kept}, cookies = {...vault.values};
      way.complete();
      await couch.settle(40);
      expect(names('Sam'), findsWidgets);
      expect(find.textContaining('Alex', skipOffstage: false), findsNothing);
      expect(kept, stored);
      expect(vault.values, cookies);
    });
  });

  testWidgets('someone with a lock shows nothing before their phone says yes', (
    tester,
  ) async {
    final alex = Member('a', 'Alex'), sam = Member('s', 'Sam');
    final house = TvHousehold([alex]);
    final vault = Shelf()
      ..values['${TvHousehold.server}'] = TvHousehold.cookie(alex);
    await evening(tester, house, vault, (couch, _) async {
      await openPeople(couch);
      await couch.press(Remote.arrowDown);
      await couch.press(Remote.select);
      house.pairs = sam;
      await couch.settle(50);
      alex.asks = alex.resting = true;
      await openPeople(couch);
      await couch.press(Remote.select);
      await couch.settle();
      expect(find.text('Alex, is it you?'), findsOneWidget);
      expect(find.text('Say yes on your phone.'), findsOneWidget);
      expect(couch.lit, ['Back to Sam']);
      plain(tester);
      expect(names('Alex'), findsNothing);
      alex.refused = true;
      await couch.settle(20);
      expect(find.text('Alex’s phone said no.'), findsOneWidget);
      await couch.press(Remote.arrowRight);
      expect(couch.lit, ['Ask again']);
      alex.said = true;
      await couch.press(Remote.select);
      await couch.settle(30);
      expect(names('Alex'), findsWidgets);
      expect(names('Sam'), findsNothing);
    });
  });

  testWidgets('a lock set while its reader was here is marked in the list', (
    tester,
  ) async {
    final alex = Member('a', 'Alex'), sam = Member('s', 'Sam');
    final house = TvHousehold([alex]);
    final vault = Shelf()
      ..values['${TvHousehold.server}'] = TvHousehold.cookie(alex);
    await evening(tester, house, vault, (couch, _) async {
      await openPeople(couch);
      await couch.press(Remote.arrowDown);
      await couch.press(Remote.select);
      house.pairs = sam;
      await couch.settle(50);
      await openPeople(couch);
      await couch.press(Remote.select);
      await couch.settle(30);
      alex.asks = true;
      await openPeople(couch);
      expect(couch.focused, 'Sam');
      await couch.press(Remote.select);
      await couch.settle(30);
      await openPeople(couch);
      expect(couch.focused, 'Alex, asks on their phone first');
    });
  });

  testWidgets('taking one person off leaves the other one to choose', (
    tester,
  ) async {
    final alex = Member('a', 'Alex'), sam = Member('s', 'Sam');
    final house = TvHousehold([alex]);
    final vault = Shelf()
      ..values['${TvHousehold.server}'] = TvHousehold.cookie(alex);
    await evening(tester, house, vault, textScale: 1.3, (couch, _) async {
      await openPeople(couch);
      await couch.press(Remote.arrowDown);
      await couch.press(Remote.select);
      house.pairs = sam;
      await couch.settle(50);
      await openPeople(couch);
      await couch.press(Remote.arrowDown);
      expect(couch.focused, 'Sam, reading now');
      await couch.press(Remote.select);
      await couch.settle();
      await couch.press(Remote.arrowDown, 6);
      expect(couch.focused, 'Take Sam off this TV');
      await couch.press(Remote.select);
      await couch.settle();
      expect(find.text('Take Sam off this TV?'), findsOneWidget);
      await couch.press(Remote.arrowRight);
      await couch.press(Remote.select);
      await couch.settle(30);
      expect(find.text('Who’s reading?'), findsOneWidget);
      expect(names('Sam'), findsNothing);
      expect(couch.lit, ['Alex']);
      plain(tester);
      await couch.press(Remote.select);
      await couch.settle(30);
      expect(names('Alex'), findsWidgets);
    });
  });
}
