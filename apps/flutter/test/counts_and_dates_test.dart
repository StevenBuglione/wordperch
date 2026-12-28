import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/i18n/moments.dart';

void main() {
  const english = ReaderStrings('en'), spanish = ReaderStrings('es');

  test('a count inside a sentence is grouped and takes its plural', () {
    expect(english.notesHighlightsCount(1, 1), '1 highlight');
    expect(spanish.notesHighlightsCount(1, 1), '1 resaltado');
    expect(english.notesHighlightsCount(12345, 12345), '12,345 highlights');
    expect(spanish.notesHighlightsCount(12345, 12345), '12.345 resaltados');
    expect(spanish.agoDays(2, 2), 'hace 2 días');
  });

  test('a year and a build number are names, not counts', () {
    expect(english.libraryYearBc(1200), '1200 BC');
    expect(spanish.libraryYearBc(1200), '1200 a. C.');
    expect(english.optionsVersionUpToDate(1298), '1298 · Up to date');
  });

  test('every clock time asks the device for its 24-hour setting', () {
    final loose = [
      for (final folder in ['lib/reader', 'lib/ui'])
        for (final file in Directory(folder).listSync(recursive: true))
          if (file is File && file.path.endsWith('.dart'))
            for (final found in RegExp(
              r'formatTimeOfDay\([^;]*?;',
            ).allMatches(file.readAsStringSync()))
              if (!found[0]!.contains('alwaysUse24HourFormat')) file.path,
    ];
    expect(loose, isEmpty);
  });

  testWidgets('dates and clock times follow the language and the device', (
    tester,
  ) async {
    final at = DateTime(2026, 3, 9, 20, 5);
    Future<String> said(String language, {bool wholeDay = false}) async {
      late String text;
      await tester.pumpWidget(
        MaterialApp(
          key: UniqueKey(),
          supportedLocales: readerLocales,
          locale: Locale(language),
          localizationsDelegates: const [
            ReaderStringsDelegate(),
            ...GlobalMaterialLocalizations.delegates,
          ],
          home: Builder(
            builder: (context) => MediaQuery(
              data: MediaQuery.of(
                context,
              ).copyWith(alwaysUse24HourFormat: wholeDay),
              child: Builder(
                builder: (context) {
                  text = dayAndTime(context, at);
                  return const SizedBox();
                },
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();
      return text.replaceAll('\u202f', ' ');
    }

    expect(await said('en'), 'Mar 9, 2026, 8:05 PM');
    expect(await said('en', wholeDay: true), 'Mar 9, 2026, 20:05');
    expect(await said('es'), '9 mar 2026, 20:05');
  });
}
