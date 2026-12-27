import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/owner_page.dart';
import 'package:wordperch_playground/reader/settings/fresh.dart';

Future<void> _settles(WidgetTester tester) async {
  for (var frame = 0; frame < 20; frame++) {
    await tester.pump(const Duration(milliseconds: 50));
  }
}

void main() {
  testWidgets(
    'a half typed server code outlives the page looking for news',
    (tester) => DeviceStorage({}).isolate(() async {
      tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        const MethodChannel('wordperch/biometrics'),
        (_) async => null,
      );
      var asked = 0;
      final api = Api(
        Uri.parse('https://books.example.com'),
        client: MockClient((request) async {
          if (request.url.path.endsWith('/admin/overview')) asked++;
          return http.Response('{"code":"admin_required"}', 401);
        }),
      );
      addTearDown(api.close);
      Future<void> show() => tester.pumpWidget(
        MaterialApp(
          locale: const Locale('en'),
          supportedLocales: readerLocales,
          localizationsDelegates: const [
            ReaderStringsDelegate(),
            ...GlobalMaterialLocalizations.delegates,
          ],
          home: OwnerPage(Access(api, browser: false), reader: true),
        ),
      );
      await show();
      await _settles(tester);
      await tester.enterText(find.byType(TextField), 'half of the code');
      final before = asked;
      for (var look = 0; look < 2; look++) {
        await tester.pump(FreshScope.pause);
        await _settles(tester);
        await show();
        await _settles(tester);
      }
      expect(asked, greaterThan(before));
      expect(find.text('half of the code'), findsOneWidget);
      expect(tester.testTextInput.isVisible, isTrue);
      await tester.pumpWidget(const SizedBox());
    }),
  );
}
