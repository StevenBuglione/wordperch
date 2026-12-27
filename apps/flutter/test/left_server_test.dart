import 'dart:convert';

import 'package:crypto/crypto.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/left_server.dart';
import 'package:wordperch_playground/data/native_session.dart';

import 'support/first_start.dart' show SampleVault;

final _server = Uri.parse('https://books.example.com');
const _token = 'a-reading-sign-in';

Future<void> _signIn(SampleVault vault, String token) =>
    NativeSession(_server.origin, vault).accept(_server, [
      'wordperch-owner=another; Path=/; Secure',
      'wordperch-reader=$token; Path=/; Secure',
    ]);

LeftServer _left(SampleVault vault) =>
    LeftServer(vault, _server, NativeSession(_server.origin, vault));

void main() {
  test(
    'a server left without an answer is told which sign-in was this phone',
    () async {
      final vault = SampleVault();
      await _signIn(vault, _token);
      await _left(vault).remember();
      await vault.write(_server.origin, null);
      final kept = vault.values.values.join();
      expect(kept, isNot(contains(_token)));
      final mark = sha256.convert(utf8.encode(_token)).bytes;
      final headers = await _left(vault).headers();
      final sent = headers['X-WordPerch-Left']!;
      expect(base64Url.decode(base64Url.normalize(sent)), mark);
      expect(sent, hasLength(43));
    },
  );

  test('it is forgotten once this phone is signed in there again', () async {
    final vault = SampleVault();
    await _signIn(vault, _token);
    await _left(vault).remember();
    await _signIn(vault, 'the-next-one');
    expect(await _left(vault).headers(), isEmpty);
    expect(vault.values.keys, [_server.origin]);
  });

  test('without a sign-in, or without storage, nothing is sent', () async {
    final vault = SampleVault();
    await _left(vault).remember();
    expect(vault.values, isEmpty);
    vault.locked = true;
    expect(await _left(vault).headers(), isEmpty);
  });
}
