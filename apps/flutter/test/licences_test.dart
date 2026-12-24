import 'dart:convert';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/licences.dart';
import 'package:wordperch_playground/reader/settings/phone_licences.dart';

import 'support/phone_tour.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  test('every font that ships has its licence on the page', () async {
    final families =
        jsonDecode(await rootBundle.loadString('FontManifest.json')) as List;
    final packed = await rootBundle.load('NOTICES.Z');
    final notices = LineSplitter.split(
      utf8.decode(gzip.decode(Uint8List.sublistView(packed))),
    ).toSet();
    for (final family in families.cast<Map<String, dynamic>>()) {
      final name = family['family'] as String;
      if (name.startsWith('packages/')) {
        expect(notices, contains(name.split('/')[1]));
      } else {
        final spaced = name == 'MaterialIcons' ? 'Material Icons' : name;
        expect(bundledLicences.keys, contains(spaced));
      }
    }
  });

  test('each licence is whole', () async {
    final entries = await readBundledLicences().toList();
    expect(entries.length, bundledLicences.length);
    for (final entry in entries) {
      final words = entry.paragraphs.map((p) => p.text).join(' ');
      expect(words.length, greaterThan(900), reason: '${entry.packages}');
    }
    expect(
      File('assets/Noto-OFL.txt').readAsStringSync(),
      File('../../tools/letters/OFL.txt').readAsStringSync(),
    );
  });

  testWidgets('a phone lists every font and opens its licence', (tester) async {
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      await tour.prefer(const PhoneLicences());
      await tour.settle();
      for (final name in bundledLicences.keys) {
        expect(find.text(name), findsOneWidget);
      }
      await tour.tap('JetBrains Mono');
      final whole = find.textContaining('OTHER DEALINGS IN THE');
      for (var i = 0; i < 40 && whole.evaluate().isEmpty; i++) {
        await tester.runAsync(
          () => Future<void>.delayed(const Duration(milliseconds: 25)),
        );
        await tour.settle(2);
      }
      expect(find.textContaining('SIL OPEN FONT LICENSE'), findsWidgets);
      expect(whole, findsOneWidget);
    });
  });
}
