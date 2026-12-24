import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/reading_settings.dart';

String _rule(String path, RegExp line) {
  final found = line.firstMatch(File(path).readAsStringSync());
  return found![1]!.replaceAll(r'\\', r'\');
}

void main() {
  final hosts = {
    'iPhone': _rule(
      'ios/Runner/AppDelegate.swift',
      RegExp(r'func displayKey[^"]*"([^"]+)"'),
    ),
    'Android': _rule(
      'android/app/src/main/java/com/wordperch/app/MainActivity.java',
      RegExp(r'boolean displayKey[^"]*"([^"]+)"'),
    ),
  };
  for (final MapEntry(key: host, value: rule) in hosts.entries) {
    test('$host accepts every setting a book is opened with', () async {
      final asked = <String>[];
      await ReadingSettings.open(
        'book',
        reader: 'reader',
        series: 'series:one',
        read: (keys) async {
          asked.addAll(keys);
          return {};
        },
      );
      await ReadingSettings.open(
        null,
        read: (keys) async {
          asked.addAll(keys);
          return {};
        },
      );
      expect(asked, contains('reader.turn@book'));
      final allowed = RegExp('^(?:$rule)\$');
      expect(asked.where((key) => !allowed.hasMatch(key)), isEmpty);
      expect(allowed.hasMatch('session.cookies'), isFalse);
    });
  }
}
