import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/location.dart';
import 'package:wordperch_playground/data/sign_in_result.dart';
import 'package:wordperch_playground/reader/provider_sign_in.dart';

void main() {
  test('reader hashes survive decoding and escaping of nested identifiers', () {
    for (final parts in [
      ['shelf', 'author', 'library/book?q=test', 'Ivy Li'],
      ['chats', 'conversation 1'],
      ['book', 'one#two'],
      ['reader', 'one', 'text/a b.xhtml'],
      ['admin', 'sign-in'],
      ['settings', 'devices'],
      ['note-history', 'abc'],
      ['place-notes', 'b'],
      ['search', 'café + home'],
    ]) {
      expect(ReaderLocation.parse(ReaderLocation(parts).hash).parts, parts);
    }
    expect(ReaderLocation.parse('#/read/a').hash, '#/reader/a');
    expect(
      ReaderLocation.parse('#/search?q=blue+sky').hash,
      '#/search/blue%20sky',
    );
    expect(
      ReaderLocation.parse('#/ask/book/one/two').public.hash,
      '#/ask/book',
    );
    expect(ReaderLocation.parse('#/signin?invite=secret').hash, '#/signin');
    for (final hash in [
      '#/shelf/unknown/f',
      '#/reader',
      '//example.org/book/123',
      'https://example.org/book/123',
      '/book/%00',
      '/reader/%FF',
      '/unrecognized',
    ]) {
      expect(ReaderLocation.parse(hash).hash, '#/', reason: hash);
    }
  });
  test(
    'provider result is a code, never arbitrary text from the address bar',
    () {
      for (final code in [
        'signed_in',
        'owner_signed_in',
        'with punctuation!',
        'z' * 41,
      ]) {
        expect(signInResult(code, 'Sample'), isNull);
      }
      expect(
        signInResult('oidc_linked', 'Sample'),
        contains('Sample account is linked'),
      );
      expect(signInResult('oidc_state_invalid', 'Sample'), contains('expired'));
      expect(
        signInResult('oidc_role_denied', 'Sample'),
        contains('isn’t allowed'),
      );
      expect(signInResult('unknown', 'Sample'), isNot(contains('unknown')));
    },
  );
  for (final enabled in [false, true]) {
    testWidgets('browser link, unlink and redirect (browser $enabled)', (
      t,
    ) async {
      var linked = true;
      final methods = <String>[];
      final api = Api(
        Uri.parse('https://example.test/base'),
        client: MockClient((request) async {
          methods.add(request.method);
          if (request.method == 'DELETE') {
            expect(request.url.path, '/base/api/v2/me/sign-in/oidc');
            linked = false;
            return http.Response('', 204);
          }
          expect(request.url.path, '/base/api/v2/me/sign-in');
          return http.Response(
            jsonEncode({
              'oidc': {'name': 'Sample'},
              if (linked) 'linked': {'linkedAt': 12400},
            }),
            200,
          );
        }),
      );
      Uri? redirect;
      final access = Access(
        api,
        browser: enabled,
        navigate: (target) => redirect = target,
        result: 'oidc_linked',
      );
      await t.pumpWidget(
        MaterialApp(home: Scaffold(body: ProviderSignIn(access))),
      );
      await t.pumpAndSettle();
      if (!enabled) {
        expect(methods, isEmpty);
        expect(find.text('Unlink'), findsNothing);
        return;
      }
      expect(methods, ['GET']);
      expect(find.textContaining('Sample account is linked'), findsOneWidget);
      expect(access.takeResult('Sample'), isNull);
      await t.tap(find.text('Unlink'));
      await t.pumpAndSettle();
      expect(methods, ['GET', 'DELETE', 'GET']);
      await t.tap(find.text('Link'));
      await t.pumpAndSettle();
      expect(
        redirect.toString(),
        'https://example.test/base/api/v2/auth/oidc/start?intent=link',
      );
      expect(methods.length, 3);
    });
  }
}
