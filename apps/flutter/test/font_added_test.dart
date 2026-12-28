import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:file_picker/file_picker.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/device_picker.dart';
import 'package:wordperch_playground/data/reader_fonts.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/typefaces.dart';

import 'support/picture_picker.dart';

void main() {
  test('an iPhone knows every kind of font it is asked to offer', () {
    const known = {'ttf', 'otf'};
    final declared = File('ios/Runner/Info.plist').readAsStringSync();
    for (final kind in fontExtensions.toSet().difference(known)) {
      expect(declared, contains('<string>$kind</string>'));
    }
  });

  testWidgets('a font that was added is listed, and nothing is said to have '
      'failed', (tester) async {
    FilePicker.platform = PicturePicker(Uint8List.fromList([1, 2, 3]));
    final added = <Json>[];
    final api = Api(
      Uri.parse('https://example.test/'),
      client: MockClient((request) async {
        final face = {
          'id': 'a',
          'family': 'Harbour',
          'style': 'Regular',
          'weight': 400,
          'format': 'ttf',
          'fileName': 'harbour.ttf',
          'size': 3,
          'sha256': 'sample',
          'createdAt': 1,
        };
        if (request.method != 'GET') added.add(face);
        return http.Response(
          jsonEncode(
            request.method != 'GET'
                ? face
                : {
                    'fonts': added,
                    'maxFileBytes': 100,
                    'maxFonts': 4,
                    'maxTotalBytes': 400,
                  },
          ),
          200,
        );
      }),
    );
    addTearDown(api.close);
    await tester.pumpWidget(
      MaterialApp(
        locale: const Locale('en'),
        supportedLocales: readerLocales,
        localizationsDelegates: const [
          ReaderStringsDelegate(),
          ...GlobalMaterialLocalizations.delegates,
        ],
        home: Typefaces(ReaderFonts(api, 'reader')),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.text('Harbour'), findsNothing);
    await tester.tap(find.text('Add font'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));
    expect(added, hasLength(1));
    expect(find.text('That didn’t work. Please try again.'), findsNothing);
    expect(find.text('Harbour'), findsOneWidget);
    await tester.pumpAndSettle(const Duration(seconds: 1));
  });
}
