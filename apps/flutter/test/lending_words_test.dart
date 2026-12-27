import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/models.g.dart' as wire;
import 'package:wordperch_playground/data/lending.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/loan_actions.dart';

const _due = 1798675200;
const _borrowed = {
  'enabled': true,
  'borrowed': {'id': 'a', 'lender': 'Kim', 'dueAt': _due, 'canRenew': true},
};
const _own = {
  'enabled': true,
  'lent': [
    {'id': 'b', 'borrower': 'Sam', 'dueAt': _due},
  ],
  'candidates': [
    {'id': 'lee', 'name': 'Lee'},
  ],
};

void main() {
  Future<void> open(
    WidgetTester tester,
    String language,
    Map<String, Object?> loans,
  ) async {
    http.Response reply(Object body) => http.Response(
      jsonEncode(body),
      200,
      headers: {'content-type': 'application/json'},
    );
    final api = Api(
      Uri.parse('http://localhost'),
      client: MockClient(
        (request) async => request.url.path.endsWith('/loans')
            ? reply(_own)
            : request.method == 'DELETE'
            ? http.Response('', 204)
            : reply({..._borrowed['borrowed']! as Json, 'canRenew': false}),
      ),
    );
    addTearDown(api.close);
    await tester.pumpWidget(
      MaterialApp(
        key: ValueKey((language, loans)),
        locale: Locale(language),
        supportedLocales: readerLocales,
        localizationsDelegates: const [
          ReaderStringsDelegate(),
          ...GlobalMaterialLocalizations.delegates,
        ],
        home: Material(
          child: LoanSheet(
            Lending(api, 'book'),
            BookLoans(wire.BookLoans.fromJson(loans)),
            () {},
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
  }

  for (final (language, note, renew, back, renewed) in [
    (
      'en',
      'Kim lent you this book until',
      'Renew for 21 more days',
      'Give it back to Kim',
      'Renewed until',
    ),
    (
      'es',
      'Kim te prestó este libro hasta el',
      'Renovar por 21 días más',
      'Devolvérselo a Kim',
      'Renovado hasta el',
    ),
  ]) {
    testWidgets('a borrowed book speaks $language', (tester) async {
      await open(tester, language, _borrowed);
      expect(find.textContaining(note), findsOneWidget);
      expect(find.text(back), findsOneWidget);
      await tester.tap(find.text(renew));
      await tester.pumpAndSettle();
      expect(find.textContaining(renewed), findsOneWidget);
    });
  }

  for (final (language, ask, lend) in [
    ('en', 'Ask Sam for it back, due', 'Lend to Lee'),
    ('es', 'Pedirle a Sam que lo devuelva, vence el', 'Prestar a Lee'),
  ]) {
    testWidgets('a book of your own speaks $language', (tester) async {
      await open(tester, language, _own);
      expect(find.textContaining(ask), findsOneWidget);
      expect(find.text(lend), findsOneWidget);
    });
  }
}
