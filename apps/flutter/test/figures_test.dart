import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/figures.dart';
import 'package:wordperch_playground/reader/admin/permissions.dart';
import 'package:wordperch_playground/reader/chat/chat_words.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/i18n/moments.dart';
import 'package:wordperch_playground/reader/intelligence/usage_words.dart';

void main() {
  const english = ReaderStrings('en'), spanish = ReaderStrings('es');

  test('Spanish turns the marks inside a number around and nothing else', () {
    expect(figuresIn('es', '1,234.5'), '1.234,5');
    expect(figuresIn('es', r'$0.15'), r'$0,15');
    expect(figuresIn('es', '2.4 MB'), '2,4 MB');
    expect(figuresIn('es', '1.2×'), '1,2×');
    expect(figuresIn('es', 'v. 2, p. 3.'), 'v. 2, p. 3.');
    expect(figuresIn('en', '1,234.5'), '1,234.5');
  });

  test('every speed that can hold a fraction is written in the language', () {
    final speed = RegExp(r"(figures\(\s*)?'(\$[^'\n]*)×'");
    final loose = [
      for (final file in Directory('lib/reader').listSync(recursive: true))
        if (file is File && file.path.endsWith('.dart'))
          for (final found in speed.allMatches(file.readAsStringSync()))
            if (found[1] == null && !found[2]!.contains('.round()'))
              '${file.path}: ${found[0]}',
    ];
    expect(loose, isEmpty);
  });

  test('a price reads the same way wherever it is shown', () {
    const listed = r'$0.15 in · $1,200.50 out per M';
    expect(priced(spanish, listed), contains(r'$0,15'));
    expect(priced(spanish, listed), contains(r'$1.200,50'));
    expect(priced(english, listed), contains(r'$1,200.50'));
    expect(receiptCost(spanish, 1234500000, 'USD'), r'$1.234,50');
    expect(receiptCost(english, 1234500000, 'USD'), r'$1,234.50');
    expect(price(spanish, {'currency': 'USD', 'amount': 20000}), '0,02 USD');
  });

  test('Spanish sets the percent sign apart', () {
    expect(spanish.readerPercent(24), '24\u00a0%');
    expect(figuresIn('es', '93%'), '93\u00a0%');
    expect(figuresIn('en', '93%'), '93%');
    expect(english.readerPercent(24), '24%');
  });

  for (final (language, said) in [
    ('en', 'Dec 5, 2026'),
    ('es', '5 dic 2026'),
  ]) {
    testWidgets('a day and its time follow the app in $language', (
      tester,
    ) async {
      late String shown;
      await tester.pumpWidget(
        MaterialApp(
          locale: Locale(language),
          supportedLocales: const [Locale('en'), Locale('es')],
          localizationsDelegates: const [
            ReaderStringsDelegate(),
            ...GlobalMaterialLocalizations.delegates,
          ],
          home: Builder(
            builder: (context) {
              shown = dayAndTime(context, DateTime(2026, 12, 5, 15, 7));
              return const SizedBox();
            },
          ),
        ),
      );
      expect(shown, startsWith(said));
      expect(shown, contains('07'));
    });
  }
}
