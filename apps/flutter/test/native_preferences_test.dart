import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/reading_settings.dart';

/// Both native hosts refuse the entire batch if even one UI preference is
/// outside the display store. Exercise the actual list the Dart client asks for.
void main() {
  for (final path in [
    'android/app/src/main/java/com/wordperch/app/MainActivity.java',
    'ios/Runner/AppDelegate.swift',
  ]) {
    test(
      '$path accepts reader batches while protecting session and account keys',
      () async {
        final source = await File(path).readAsString();
        final pattern = RegExp(
          r'"(\^\(alerts[^"]+\$)"',
        ).allMatches(source).single.group(1)!;
        final permitted = RegExp(pattern);
        final unsupported = <String>[];
        Future<SettingMap> read(List<String> keys) async {
          unsupported.addAll(keys.where((k) => !permitted.hasMatch(k)));
          return {'welcomed': '1', 'appearance.v1': '{"labels":false}'};
        }

        final style = await ReadingSettings.open(null, read: read);
        expect(style.welcomed, isTrue);
        expect(style.chrome.enabled('labels'), isFalse);
        await ReadingSettings.open(
          'book-id',
          reader: 'reader-id',
          series: 'series:24',
          read: read,
        );
        await ReadingSettings.open(
          'book-id',
          reader: 'reader-id',
          series: 'book:book-id',
          read: read,
        );
        expect(unsupported, isEmpty);
        for (final key in [
          'session.cookies',
          'server',
          'wordperch.session.cookies',
          'appearance.v2',
          'appearance.v1.extra',
          'appearanceXv1',
          'account',
          'keychain.namespace',
        ]) {
          expect(permitted.hasMatch(key), isFalse, reason: key);
        }
      },
    );
  }
}
