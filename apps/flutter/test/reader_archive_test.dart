import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/reader_exports.dart';
import 'package:wordperch_playground/domain/import_report.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/archive_actions.dart';

import 'library_test.dart' show click;
import 'reader_ui_test.dart' show fixture;
import 'support/settings.dart';

void main() {
  test(
    'import report preserves skipped items, unmatched books and unplaced notes',
    () {
      expect(importReport({}), 'Nothing new to put back.');
      final report = importReport({
        'marks': 2,
        'ratings': 1,
        'shelves': 2,
        'alreadyHere': 1,
        'missingBooks': ['One', 'Two', 'Three', 'Four'],
        'unplaced': ['a'],
      });
      expect(report, contains('3 marks, 2 shelves'));
      expect(report, contains('1 already here'));
      expect(report, contains('One note’s passage'));
      expect(report, contains('4 books are missing'));
      expect(report, isNot(contains('Four')));
    },
  );
  test(
    'book archive uses a single server-scoped ticket and unmodified import bytes',
    () async {
      final ticket = 'f' * 43;
      final bytes = Uint8List.fromList([80, 75, 0, 1, 2, 255]);
      const options = {'book': 'b', 'format': 'markdown', 'folder': 'Notes'};
      final api = fixture(
        intercept: (r) async {
          expect(r.method, 'POST');
          if (r.url.path.endsWith('/export-link')) {
            expect(jsonDecode(r.body), {
              ...options,
              'notes': true,
              'reading': true,
              'ask': true,
            });
            return http.Response(
              jsonEncode({'path': 'api/v2/me/export?ticket=$ticket'}),
              200,
            );
          }
          expect(r.url.path, '/api/v2/me/import');
          expect(r.headers['content-type'], 'application/octet-stream');
          expect(r.bodyBytes, bytes);
          return http.Response('{"notes":1}', 200);
        },
      );
      final client = ReaderExports(api);
      expect(
        (await client.archive(options)).toString(),
        'https://example.test/api/v2/me/export?ticket=$ticket',
      );
      expect(await client.restore(bytes), {'notes': 1});
      await expectLater(
        api.call(Operation.postMeImport, archive: bytes, body: options),
        throwsArgumentError,
      );
    },
  );
  test('paired display cannot export, restore or delete reader data', () async {
    final attempts = <String>[];
    final api = fixture(
      tv: true,
      intercept: (r) async {
        attempts.add(r.url.path);
        return null;
      },
    );
    await expectLater(api.deleteProfile(), throwsA(isA<ApiFailure>()));
    await expectLater(ReaderExports(api).archive({}), throwsA(anything));
    await expectLater(
      ReaderExports(api).restore(Uint8List(1)),
      throwsA(anything),
    );
    expect(attempts, isEmpty);
  });
  for (final d in Display.values) {
    testWidgets('${d.name} personal archive options and forget confirmation', (
      t,
    ) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      final deletes = <String>[];
      final api = fixture(
        tv: d.couch,
        intercept: (r) async {
          if (r.method == 'DELETE') {
            deletes.add(r.url.path);
            return http.Response('', 204);
          }
          return null;
        },
      );
      await t.pumpWidget(ReaderApplication(api));
      await t.pumpAndSettle();
      Future<void> tap(String name, {bool above = false}) async {
        if (find.text(name).evaluate().isEmpty) {
          await t.scrollUntilVisible(
            find.text(name),
            above ? -145 : 145,
            scrollable: settingsScroll(),
            maxScrolls: 18,
          );
        }
        final target = find.text(name).last;
        await t.ensureVisible(target);
        await t.pumpAndSettle();
        await t.tap(target);
        await t.pumpAndSettle();
      }

      await click(t, 'Account');
      await tap('Settings');
      await tap('Privacy');
      if (d.couch) {
        expect(find.byType(ArchiveActions), findsNothing);
        expect(find.text('Forget a book'), findsNothing);
      } else {
        await tap('Export your data');
        await tap('Notes and highlights');
        await tap('Reading');
        await tap('Ask history');
        final button = find.ancestor(
          of: find.text('Download'),
          matching: find.byWidgetPredicate((w) => w is FilledButton),
        );
        expect(t.widget<FilledButton>(button).onPressed, isNull);
        final option = find.text('Markdown files');
        if (option.evaluate().isEmpty) {
          await t.scrollUntilVisible(
            option,
            -145,
            scrollable: settingsScroll(),
          );
        }
        await tap('Markdown files');
        expect(t.widget<FilledButton>(button).onPressed, isNotNull);
        await click(t, 'Back');
        await tap('Delete my profile');
        await tap('Cancel');
        await tap('Forget a book', above: d.mobile);
        await tap('The Lantern');
        await tap('Cancel');
        expect(deletes, isEmpty);
        await tap('The Lantern');
        await tap('Forget');
        expect(deletes, ['/api/v2/me/books/test']);
        expect(find.text('No books started yet'), findsOneWidget);
      }
      await t.pumpWidget(const SizedBox.shrink());
      await t.pumpAndSettle();
    });
  }
}
