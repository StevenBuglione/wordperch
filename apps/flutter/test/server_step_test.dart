import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/paired_routes.dart';
import 'package:flutter/services.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:wordperch_playground/native_main.dart' show NativeReader;
import 'package:wordperch_playground/native/installation.dart';
import 'package:wordperch_playground/reader/server_step.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/ui/scan_code.dart';

void main() {
  const channel = MethodChannel('wordperch/installation');
  test('server checks precede pairing and carry no credentials', () async {
    final host = Uri.parse('https://books.example.com/one');
    for (final state in ['claim_required', 'owner_exists']) {
      for (final configured in [false, true]) {
        final paths = <String>[];
        final result = await setupLink(
          host,
          MockClient((request) async {
            expect(request.method, 'GET');
            expect(request.headers.containsKey('Cookie'), isFalse);
            expect(request.headers.containsKey('Authorization'), isFalse);
            paths.add(request.url.path);
            if (request.url.path.endsWith('/status')) {
              return http.Response('{"state":"$state"}', 200);
            }
            return http.Response(
              '{"apiMajor":2,"libraryConfigured":$configured}',
              200,
            );
          }),
        );
        expect(paths, [
          '/one/api/v2/setup/status',
          if (state == 'owner_exists') '/one/api/v2/capabilities',
        ]);
        expect(
          result,
          state == 'owner_exists' && configured
              ? null
              : 'https://books.example.com/one/reader/#/setup',
        );
      }
    }
    expect(() => forDisplay(Operation.setupStatus), throwsUnsupportedError);
    await expectLater(
      setupLink(host, MockClient((_) async => http.Response('{}', 200))),
      throwsA(isA<ApiFailure>()),
    );
  });
  for (final d in Display.values) {
    testWidgets('${d.name} address entry and web handoff', (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      final messenger =
          TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
      messenger.setMockMethodCallHandler(
        channel,
        (call) async => call.method == 'installation'
            ? {'tv': d.couch}
            : <String, String>{},
      );
      addTearDown(() => messenger.setMockMethodCallHandler(channel, null));
      FlutterSecureStorage.setMockInitialValues({});
      await t.pumpWidget(const NativeReader());
      await t.pumpAndSettle();
      expect(find.text('Connect to your server'), findsOneWidget);
      if (d.couch) {
        expect(find.byType(TextField), findsNothing);
        await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
        await t.pumpAndSettle();
        expect(t.testTextInput.isVisible, isFalse);
        await t.sendKeyEvent(LogicalKeyboardKey.select);
        await t.pumpAndSettle();
      }
      expect(t.testTextInput.isVisible, isTrue);
      expect(
        t.getSemantics(find.byType(TextField)).label,
        contains('Server address'),
      );
      await t.enterText(find.byType(TextField), 'bad host');
      await t.testTextInput.receiveAction(TextInputAction.done);
      await t.pumpAndSettle();
      expect(
        find.textContaining("Enter your server's address"),
        findsOneWidget,
      );
      if (d.couch) expect(find.byType(TextField), findsNothing);
      const url = 'https://books.example.com/shelf/reader/#/setup';
      int count = 0;
      await t.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: FinishOnWeb(
              tv: d.couch,
              link: url,
              retry: () => count++,
              another: () => count++,
              busy: false,
            ),
          ),
        ),
      );
      await t.pumpAndSettle();
      expect(t.widget<ScanCode>(find.byType(ScanCode)).url, url);
      expect(
        t.widget<ScanCode>(find.byType(ScanCode)).side,
        d.couch ? 220 : 168,
      );
      for (final label in ['Check again', 'Use another address']) {
        final button = find.text(label);
        await t.ensureVisible(button);
        await t.pumpAndSettle();
        await t.tap(button);
        await t.pumpAndSettle();
      }
      expect(count, 2);
      expect(t.takeException(), isNull);
    });
  }
  test('only manual entry completes an omitted HTTPS scheme', () {
    for (final input in [
      'books.example.com',
      ' books.example.com/reader/ ',
      'https://books.example.com/',
    ]) {
      expect(enteredServer(input).toString(), 'https://books.example.com');
    }
    expect(
      enteredServer('books.example.com:8443/one/reader').toString(),
      'https://books.example.com:8443/one',
    );
    expect(() => normalizeServer('books.example.com'), throwsFormatException);
    for (final bad in [
      '',
      'a b',
      'a\\b',
      'a@b',
      '/reader',
      '//books.example.com',
      'http://localhost',
      'file:///book',
      'example.org?a',
      'x#y',
    ]) {
      expect(() => enteredServer(bad), throwsFormatException, reason: bad);
    }
  });
}
