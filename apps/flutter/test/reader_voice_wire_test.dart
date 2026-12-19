import 'dart:async';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';

class _Session implements SessionCookies {
  final reads = <Uri>[];
  @override
  Future<String?> load(Uri address) async {
    reads.add(address);
    return 'reader=synthetic';
  }

  @override
  Future<void> accept(Uri address, List<String> cookies) async =>
      fail('Unexpected cookie change');
  @override
  Future<void> clear() async => fail('Unexpected cookie change');
}

void main() {
  late HttpServer server;
  late Uri origin;
  late _Session session;
  late Api api;
  setUp(() async {
    server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    origin = Uri.parse('http://127.0.0.1:${server.port}/private/');
    session = _Session();
    api = Api(
      origin,
      client: http.Client(),
      cookies: session,
      timeout: const Duration(seconds: 3),
    );
  });
  tearDown(() async {
    api.close();
    await server.close(force: true);
  });
  test(
    'only the reader origin receives the upgrade and its scoped cookie',
    () async {
      final seen = Completer<String>();
      final ended = Completer<void>();
      server.listen((request) async {
        seen.complete(
          '${request.uri} ${request.headers.value("Origin")} ${request.headers.value("Cookie")}',
        );
        final ws = await WebSocketTransformer.upgrade(request);
        try {
          await for (final data in ws) {
            ws.add(data);
          }
        } finally {
          await ws.close();
          ended.complete();
        }
      });
      final socket = await api.openReaderVoice();
      const path = '/private/api/v2/me/voice/live';
      expect(await seen.future, '$path ${origin.origin} reader=synthetic');
      expect(session.reads, [origin.resolve(path)]);
      final frames = StreamIterator(socket.frames);
      socket.send('{"type":"listen"}');
      expect(await frames.moveNext(), isTrue);
      expect(frames.current, '{"type":"listen"}');
      socket.send(Uint8List.fromList([0, 1, 2, 3]));
      expect(await frames.moveNext(), isTrue);
      expect(frames.current, [0, 1, 2, 3]);
      api.close();
      expect(await frames.moveNext(), isFalse);
      await ended.future.timeout(const Duration(seconds: 3));
    },
  );
  test(
    'a redirect never carries reader credentials to another route',
    () async {
      final paths = <String>[];
      server.listen((request) async {
        paths.add(request.uri.path);
        if (request.uri.path == '/other') {
          await request.response.close();
        } else {
          await request.response.redirect(origin.resolve('/other'));
        }
      });
      await expectLater(api.openReaderVoice(), throwsA(isA<ApiFailure>()));
      expect(paths, ['/private/api/v2/me/voice/live']);
    },
  );
  test('TV and closed clients cannot even read the cookie', () async {
    final paired = Api(
      origin,
      client: http.Client(),
      cookies: session,
      isDisplay: true,
    );
    await expectLater(paired.openReaderVoice(), throwsA(isA<ApiFailure>()));
    paired.close();
    api.close();
    await expectLater(api.openReaderVoice(), throwsA(isA<ApiFailure>()));
    expect(session.reads, isEmpty);
  });
}
