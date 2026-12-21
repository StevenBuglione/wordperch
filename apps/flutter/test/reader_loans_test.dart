import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/reader_exports.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';

import 'library_test.dart' show click;
import 'reader_ui_test.dart' show fixture;

void main() {
  const book = {'id': 'test', 'title': 'The Lantern', 'library': 'Stories'};
  const loan = {
    'id': 'l',
    'dueAt': 1860000000,
    'canRenew': true,
    'lender': 'Gale',
  };
  final ticket = 'z' * 43;
  test(
    'original ticket never accepts a different authority, path, or second query',
    () async {
      const base = 'api/v2/editions/e/content';
      var target = '$base?ticket=$ticket';
      final api = fixture(
        intercept: (r) async => r.url.path.endsWith('/content-link')
            ? http.Response(jsonEncode({'path': target}), 200)
            : null,
      );
      final repo = ReaderExports(api);
      final copy = CatalogBook.fromJson(book);
      expect(
        (await repo.original(copy)).toString(),
        'https://example.test/$target',
      );
      for (final bad in [
        'https://other.invalid/$base',
        '/$base',
        'api/v2/editions/b/content',
        'api/v2/me/export',
        'api/v2/../$base',
      ]) {
        target = '$bad?ticket=$ticket';
        await expectLater(repo.original(copy), throwsA(isA<ApiFailure>()));
      }
      for (final bad in ['short', '$ticket&redirect=abc', '$ticket#other']) {
        target = '$base?ticket=$bad';
        await expectLater(repo.original(copy), throwsA(isA<ApiFailure>()));
      }
    },
  );
  test('no original ticket for a loan or a paired session', () async {
    for (final tv in [true, false]) {
      final calls = <String>[];
      final api = fixture(
        tv: tv,
        intercept: (r) async {
          calls.add(r.url.path);
          return null;
        },
      );
      await expectLater(
        ReaderExports(
          api,
        ).original(CatalogBook.fromJson({...book, if (!tv) 'loan': loan})),
        throwsA(isA<ApiFailure>()),
      );
      expect(calls, isEmpty);
    }
  });
  for (final d in Display.values) {
    testWidgets(
      'book access on ${d.name} respects loan and paired restrictions',
      (t) async {
        t.view.devicePixelRatio = 1;
        t.view.physicalSize = Size(d.w, d.h);
        addTearDown(t.view.reset);
        var requests = 0;
        final api = fixture(
          tv: d.couch,
          intercept: (r) async {
            if (r.url.path.endsWith('/loans')) {
              requests++;
              return http.Response(
                jsonEncode({'enabled': true, 'borrowed': loan}),
                200,
              );
            }
            if (r.url.path.endsWith('/books/test/detail')) {
              return http.Response(
                jsonEncode({
                  'canRead': true,
                  'book': {...book, 'loan': loan},
                }),
                200,
              );
            }
            return null;
          },
        );
        await t.pumpWidget(ReaderApplication(api));
        await t.pumpAndSettle();
        await click(t, d.couch ? 'About the book' : 'The Lantern');
        expect(find.text('Download original'), findsNothing);
        expect(find.textContaining('Borrowed from Gale until'), findsOneWidget);
        await click(t, 'Book actions');
        expect(find.text('Keep on this device'), findsNothing);
        expect(requests, d.couch ? 0 : 1);
        if (!d.couch) {
          final row = find.text('Borrowed from Gale');
          await t.ensureVisible(row);
          await t.pumpAndSettle();
          await t.tap(row);
          await t.pumpAndSettle();
          expect(find.text('Renew for 21 more days'), findsOneWidget);
          expect(find.text('Give it back to Gale'), findsOneWidget);
        }
        await t.pumpWidget(const SizedBox.shrink());
        await t.pumpAndSettle();
      },
    );
  }
}
