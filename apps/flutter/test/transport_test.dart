import 'dart:async';
import 'dart:convert';
import 'dart:io' show HandshakeException;

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/edition.dart';
import 'package:wordperch_playground/data/native_session.dart';
import 'package:wordperch_playground/data/progress.dart';

class _Vault implements CookieVault {
  final map = <String, String>{};
  @override
  Future<String?> read(String origin) async => map[origin];
  @override
  Future<void> write(String origin, String? value) async {
    if (value == null) {
      map.remove(origin);
    } else {
      map[origin] = value;
    }
  }
}

final server = Uri.parse('https://server.example:8443/books/');
Api apiWith(
  Future<http.Response> Function(http.Request) f, {
  SessionCookies? jar,
}) {
  final api = Api(server, client: MockClient(f), cookies: jar);
  addTearDown(api.close);
  return api;
}

Matcher fails(String reason) =>
    throwsA(isA<ApiFailure>().having((e) => e.code, 'code', reason));

void main() {
  test('an answer names its closer reason beside the one older apps know', () {
    Future<void> asks(Map<String, Object> answer) => expectLater(
      apiWith(
        (_) async => http.Response(jsonEncode(answer), 503),
      ).call(Operation.getMarketplace),
      fails(answer['because'] as String? ?? 'upstream_unavailable'),
    );
    return Future.wait([
      asks({'code': 'upstream_unavailable'}),
      asks({'code': 'upstream_unavailable', 'because': 'library_plugin_off'}),
    ]);
  });

  test('a certificate the device refuses is told apart from no answer', () {
    final api = apiWith((_) async => throw const HandshakeException('refused'));
    return Future.wait([
      expectLater(api.get(Operation.capabilities), fails('untrusted')),
      expectLater(
        api.lines(Operation.capabilities).drain<void>(),
        fails('untrusted'),
      ),
    ]);
  });

  test(
    'origin, exact path boundary, expiry and logout survive restart',
    () async {
      final vault = _Vault();
      NativeSession connect() => NativeSession(server.origin, vault);
      final jar = connect();
      await jar.accept(server, [
        'bad=1; Domain=example',
        'stale=1; Max-Age=0',
        'a=1; Secure; Path=/books',
        'b=2; HttpOnly; Path=/',
      ]);
      expect(await connect().load(server), 'a=1; b=2');
      expect(await connect().load(server.resolve('/bookshelf')), 'b=2');
      for (final other in [
        server.replace(port: 1234),
        server.replace(host: 'sub.server.example'),
        server.replace(scheme: 'http'),
      ]) {
        expect(await jar.load(other), isNull);
        await jar.accept(other, ['c=3']);
      }
      await jar.accept(server, ['a=; Path=/books']);
      expect(await connect().load(server), 'b=2');
      final api = apiWith((r) async {
        expect(r.headers['Origin'], server.origin);
        expect(r.headers['Cookie'], 'b=2');
        return http.Response('', 204);
      }, jar: connect());
      await api.signOut();
      expect(await connect().load(server), isNull);
      expect(vault.map, isEmpty);
    },
  );

  test(
    'damaged persisted sessions and insecure secure-cookie transport',
    () async {
      final vault = _Vault();
      vault.map[server.origin] = 'truncated';
      expect(await NativeSession(server.origin, vault).load(server), isNull);
      expect(vault.map, isEmpty);
      final plain = server.replace(scheme: 'http');
      final jar = NativeSession(plain.origin, vault);
      await jar.accept(plain, ['secret=a; Secure']);
      expect(await jar.load(plain), isNull);
    },
  );

  test('address paths cannot change the origin or inject query fields', () {
    final api = apiWith((_) async => throw StateError('No requests expected'));
    Uri make(String id) => api.address(Operation.bookDetail, path: {'id': id});
    for (final id in ['', '..', '.', ' ', '\r']) {
      expect(() => make(id), throwsArgumentError);
    }
    expect(() => api.address(Operation.bookDetail), throwsArgumentError);
    expect(
      () => api.address(Operation.signOut, path: {'id': 'x'}),
      throwsArgumentError,
    );
    const odd = '//host/path?query=2#name';
    expect(make(odd).origin, server.origin);
    expect(make(odd).pathSegments, ['books', 'api', 'v2', 'books', odd]);
    expect(make(odd).hasQuery, false);
    expect(make(odd).hasFragment, false);
    for (final bad in [
      'data:text/plain,none',
      'https://user:pw@host',
      'https://host?query',
      '/reader',
    ]) {
      expect(
        () => Api(
          Uri.parse(bad),
          client: MockClient(
            (_) async => throw StateError('No requests expected'),
          ),
        ),
        throwsArgumentError,
      );
    }
  });

  test(
    'browser leaves cookies and Origin to the browser and bounds replies',
    () async {
      final api = apiWith((r) async {
        expect(r.headers['Cookie'], isNull);
        expect(r.headers['Origin'], isNull);
        return http.Response('<html>gateway error</html>', 200);
      });
      await expectLater(api.get(Operation.signOut), fails('invalid_response'));
      await expectLater(
        api.call(Operation.currentOwner, limit: 4),
        fails('response_too_large'),
      );
    },
  );

  test('closing a session ignores pending replies', () async {
    final reply = Completer<http.Response>();
    final api = apiWith((_) => reply.future);
    final check = expectLater(
      api.get(Operation.currentOwner),
      fails('cancelled'),
    );
    api.close();
    reply.complete(http.Response('{}', 200));
    await check;
    await expectLater(api.get(Operation.currentOwner), fails('cancelled'));
  });

  test(
    'progress is conditional and a stale response never causes a second write',
    () async {
      var count = 0;
      final api = apiWith((r) async {
        count++;
        expect(r.headers['If-Match'], '"4"');
        expect(r.headers['WordPerch-Reader'], 'reader');
        expect(r.headers['Idempotency-Key'], 'fixed');
        return http.Response(
          '{"code":"checkpoint_changed","current":{"revision":5,"href":"b","offset":99}}',
          412,
        );
      });
      final result = await Progress(
        api,
        'edition',
        'reader',
      ).save(href: 'a', offset: 15, revision: 4, key: 'fixed');
      expect(result.moved, true);
      expect(result.current?.offset, 99);
      expect(count, 1);
    },
  );

  test('uncertain evidence reuses one operation until confirmed', () async {
    final sent = <Json>[];
    final api = apiWith((r) async {
      if (r.url.path.endsWith('/writer')) {
        return http.Response('{"epoch":"test","offset":0,"expiresAt":1}', 200);
      }
      final body = jsonDecode(r.body) as Json;
      sent.add(body);
      if (sent.length == 1) throw http.ClientException('offline');
      return http.Response(jsonEncode({...body, 'expiresAt': 1}), 200);
    });
    final w = await Progress(api, 'e', 'u').start('a', 0, 0);
    await expectLater(w.confirm(15), fails('network'));
    expect(w.end, 0);
    await expectLater(w.confirm(17), throwsStateError);
    await w.confirm(15);
    await w.confirm(17);
    expect(sent[0], sent[1]);
    expect(sent.last['operationId'], isNot(sent.first['operationId']));
    expect(sent.last['sequence'], 2);
    expect(w.end, 17);
  });

  test(
    'edition identity, contiguous offsets and digests are required',
    () async {
      final copy = {
        'editionId': 'e',
        'title': 'Book',
        'sourceSha256': 'x',
        'textVersion': 1,
      };
      final b = {
        'id': 'one',
        'href': 'ch',
        'spineIndex': 0,
        'start': 0,
        'end': 2,
        'sha256': 'incorrect',
      };
      Edition load(Json value) => Edition.fromJson(copy, {
        ...copy,
        'blocks': [b],
        ...value,
      });
      expect(() => load({'editionId': 'again'}), fails('edition_changed'));
      expect(
        () => load({
          'blocks': [
            {...b, 'start': 1},
          ],
        }),
        fails('invalid_manifest'),
      );
      final api = apiWith(
        (_) async =>
            http.Response(jsonEncode({'descriptor': b, 'text': 'ok'}), 200),
      );
      await expectLater(
        Editions(api).chapter(load({}), 'ch'),
        fails('block_changed'),
      );
    },
  );
}
