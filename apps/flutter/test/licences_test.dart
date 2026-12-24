import 'dart:convert';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/licences.dart';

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

  testWidgets('the page lists the fonts', (tester) async {
    tester.view
      ..physicalSize = const Size(402, 874)
      ..devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      MaterialApp(
        home: Builder(
          builder: (context) => TextButton(
            onPressed: () => showLicences(context),
            child: const Text('Licences'),
          ),
        ),
      ),
    );
    await tester.tap(find.text('Licences'));
    for (var i = 0; i < 40 && find.text('Inter').evaluate().isEmpty; i++) {
      await tester.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 50)),
      );
      await tester.pump(const Duration(milliseconds: 100));
    }
    for (final name in ['Inter', 'JetBrains Mono', 'Newsreader']) {
      await tester.scrollUntilVisible(
        find.text(name),
        300,
        scrollable: find.byType(Scrollable).last,
      );
      expect(find.text(name), findsOneWidget);
    }
  });
}
