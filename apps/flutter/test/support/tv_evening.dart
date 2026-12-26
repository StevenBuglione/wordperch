import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/native/installation.dart';
import 'package:wordperch_playground/native_main.dart';
import 'package:wordperch_playground/reader/device_style.dart';

import 'couch.dart';
import 'tv_household.dart';

const _channel = MethodChannel('wordperch/people-test');

Future<void> evening(
  WidgetTester tester,
  TvHousehold house,
  Shelf vault,
  Future<void> Function(Couch couch, Map<String, String> kept) body, {
  double textScale = 1,
  String language = 'en',
}) async {
  TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
      .setMockMethodCallHandler(
        _channel,
        (call) async => call.method == 'finishImport' ? true : {'tv': true},
      );
  Couch.screen(tester);
  tester.platformDispatcher.textScaleFactorTestValue = textScale;
  addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
  vault.values['last-server'] = '${TvHousehold.server}';
  final values = {'ui.language': language, 'welcomed': '1', 'mode': 'DARK'};
  await DeviceStorage(values).isolate(() async {
    await tester.pumpWidget(
      NativeReader(
        style: DeviceStyle(await ReadingSettings.open(null)),
        installations: Installations(vault, channel: _channel),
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

Future<void> openPeople(Couch couch) async {
  await couch.back();
  await couch.press(Remote.arrowUp, 9);
  expect(couch.focused, contains('Who’s reading?'));
  await couch.press(Remote.select);
  await couch.settle();
}
