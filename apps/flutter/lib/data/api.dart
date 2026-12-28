import 'dart:async';
import 'dart:convert';
import 'dart:math';
import 'dart:typed_data';

import 'package:http/http.dart' as http;

import '../domain/store_build.dart';
import '../domain/wire_values.dart' show ApiFailure, Json;
import 'api/operations.g.dart';
import 'request_watch.dart';
import 'secure_connection.dart'
    if (dart.library.js_interop) 'secure_connection_web.dart';
import 'store_rules.dart';
import 'voice_native.dart' if (dart.library.js_interop) 'voice_browser.dart';
import 'voice_wire.dart';
import 'which_reading.dart';

export '../domain/wire_values.dart' show ApiFailure, Json;
export 'api/operations.g.dart';

part 'json_lines.dart';

String operationId() {
  const alphabet = 'abcdefghijklmnopqrstuvwxyz0123456789';
  final rng = Random.secure();
  return List.generate(
    24,
    (_) => alphabet[rng.nextInt(alphabet.length)],
  ).join();
}

abstract interface class SessionCookies {
  Future<String?> load(Uri address);
  Future<void> accept(Uri address, List<String> cookies);
  Future<void> clear();
}

class Reply {
  const Reply(this.status, this.bytes, {this.type, this.headers = const {}});
  final int status;
  final Map<String, String> headers;
  final String? type;
  final Uint8List bytes;
  List<Json> get objects {
    try {
      final data = jsonDecode(utf8.decode(bytes));
      if (data is List && data.every((v) => v is Json)) {
        return data.cast<Json>();
      }
    } on FormatException catch (_) {}
    throw const ApiFailure(502, 'invalid_response');
  }

  Json get object {
    try {
      final value = jsonDecode(utf8.decode(bytes));
      if (value is Json) return value;
    } on FormatException catch (_) {}
    throw const ApiFailure(502, 'invalid_response');
  }
}

class Api {
  Api(
    this.server, {
    required http.Client client,
    this.isDisplay = false,
    SessionCookies? cookies,
    this.timeout = const Duration(seconds: 30),
    this.device,
    this.uploadTimeout = const Duration(minutes: 10),
    this.powers = const PluginPowers(),
    this.watch,
  }) : _client = client,
       _cookies = cookies {
    if (!server.hasAuthority ||
        server.host.isEmpty ||
        !{'https', 'http'}.contains(server.scheme) ||
        server.userInfo.isNotEmpty ||
        server.hasQuery ||
        server.hasFragment) {
      throw ArgumentError('Choose a WordPerch server address.');
    }
  }
  final Uri server;
  final bool isDisplay;
  final http.Client _client;
  final SessionCookies? _cookies;
  Future<String?> cookieFor(Uri address) async => _cookies?.load(address);
  final Duration timeout, uploadTimeout;
  final Future<Map<String, String>>? device;
  final PluginPowers powers;
  final RequestWatch? watch;
  String? language;
  bool _closed = false;
  void Function()? onUnauthorized;
  void Function(String mark)? onChanged;
  final _inFlight = <Completer<void>>{};

  Uri address(
    Operation op, {
    Map<String, String> path = const {},
    Map<String, String> query = const {},
  }) {
    final used = <String>{};
    final segments = op.path.substring(1).split('/').map((segment) {
      if (!segment.startsWith('{')) return segment;
      final name = segment.substring(1, segment.length - 1);
      final value = path[name];
      if (value == null ||
          value.trim().isEmpty ||
          value == '.' ||
          value == '..' ||
          value.contains(RegExp(r'[\x00-\x1f]'))) {
        throw ArgumentError('Invalid path parameter $name');
      }
      used.add(name);
      return value;
    }).toList();
    if (used.length != path.length) {
      throw ArgumentError('Unexpected path parameter');
    }
    if (op == Operation.pluginEndpointPost) {
      final tail = segments.removeLast();
      if (!RegExp(r'^[a-z0-9-]+(/[A-Za-z0-9_-]+)*$').hasMatch(tail)) {
        throw ArgumentError('Invalid plugin endpoint');
      }
      segments.addAll(tail.split('/'));
    }
    return server.replace(
      pathSegments: [
        ...server.pathSegments.where((s) => s.isNotEmpty),
        ...segments,
      ],
      queryParameters: query.isEmpty ? null : query,
    );
  }

  Future<Json> get(
    Operation op, {
    Map<String, String> path = const {},
    Map<String, String> query = const {},
    Json? body,
    String? reader,
  }) async => (await call(
    op,
    path: path,
    query: query,
    body: body,
    reader: reader,
  )).object;

  Future<Reply> call(
    Operation op, {
    Map<String, String> path = const {},
    Map<String, String> query = const {},
    Object? body,
    Uint8List? archive,
    Uint8List? fontFile,
    String? reader,
    String? display,
    String? surface,
    String? idempotencyKey,
    int? revision,
    WhichReading reading = anyReading,
    int? finishedAt,
    String? known,
    ({int from, int to})? span,
    Set<int> allow = const {},
    Completer<void>? cancellation,
    Duration? requestTimeout,
    bool Function(List<int>)? onChunk,
    int limit = 32 * 1024 * 1024,
  }) async {
    if (_closed) throw const ApiFailure(0, 'cancelled');
    if (powers.store && leftOutOfStores.contains(op)) {
      throw const ApiFailure(403, 'not_in_this_app');
    }
    if (isDisplay) op = forDisplay(op);
    final uri = address(op, path: path, query: query);
    final abort = cancellation ?? Completer<void>();
    final request = http.AbortableRequest(
      op.method,
      uri,
      abortTrigger: abort.future,
    )..followRedirects = false;
    final headers = request.headers;
    final most = switch (op) {
      Operation.folderUpload => 128 * 1024 * 1024,
      Operation.sendBookPart => 8 * 1024 * 1024,
      _ => 0,
    };
    if (archive != null && most > 0) {
      if (body != null ||
          fontFile != null ||
          archive.isEmpty ||
          archive.length > most) {
        throw ArgumentError('Invalid book upload');
      }
      headers['content-type'] = 'application/octet-stream';
      request.bodyBytes = archive;
    } else if (archive != null && op == Operation.postMeImport) {
      if (body != null ||
          fontFile != null ||
          archive.length > 32 * 1024 * 1024) {
        throw ArgumentError('Invalid reader archive');
      }
      headers['content-type'] = 'application/octet-stream';
      request.bodyBytes = archive;
    } else if (archive != null &&
        (op == Operation.adminAuthorPortraitReplace ||
            op == Operation.chooseOwnCover)) {
      if (body != null ||
          fontFile != null ||
          archive.isEmpty ||
          archive.length > 10 * 1024 * 1024) {
        throw ArgumentError('Invalid picture upload');
      }
      headers['content-type'] = 'application/octet-stream';
      request.bodyBytes = archive;
    } else if (fontFile != null) {
      if (op != Operation.addReaderFont ||
          archive != null ||
          body != null ||
          fontFile.isEmpty ||
          fontFile.length > 10 * 1024 * 1024) {
        throw ArgumentError('Invalid font upload');
      }
      headers['content-type'] = 'application/octet-stream';
      request.bodyBytes = fontFile;
    } else if (archive != null) {
      if (op != Operation.adminInstallPlugin ||
          body != null ||
          archive.length > 64 * 1024 * 1024) {
        throw ArgumentError('Invalid plugin upload');
      }
      headers['content-type'] = 'application/wasm';
      request.bodyBytes = archive;
    } else if (body != null) {
      headers['content-type'] = 'application/json; charset=utf-8';
      request.bodyBytes = utf8.encode(jsonEncode(body));
    }
    if (reader != null && !isDisplay) {
      headers[switch (op) {
            Operation.saveCheckpoint ||
            Operation.saveAudiobookPlace => 'WordPerch-Reader',
            _ => 'X-WordPerch-Reader',
          }] =
          reader;
    }
    if (language case final spoken?) headers['Accept-Language'] = spoken;
    if (display != null) headers['X-WordPerch-Display'] = display;
    if (surface != null) headers['X-WordPerch-Surface'] = surface;
    if (idempotencyKey != null) headers['Idempotency-Key'] = idempotencyKey;
    if (revision != null) {
      headers[revision == 0 ? 'If-None-Match' : 'If-Match'] = revision == 0
          ? '*'
          : '"$revision"';
    }
    headers.addAll(reading.headers);
    if (finishedAt != null) headers[finishedHeader] = '$finishedAt';
    if (known != null) headers['If-None-Match'] = known;
    if (span != null) headers['Range'] = 'bytes=${span.from}-${span.to}';
    final trace = watch?.trace();
    if (trace != null) {
      headers['traceparent'] = '00-${trace.trace}-${trace.span}-01';
      watch!.asked(op, query, trace);
    }
    final took = Stopwatch()..start();
    void answered(int? status) {
      if (trace == null) return;
      watch!.answered(
        op,
        trace,
        took.elapsed,
        status: status,
        waits:
            onChunk != null ||
            archive != null ||
            fontFile != null ||
            query.containsKey('wait'),
      );
    }

    _inFlight.add(abort);
    Future<Reply> send() async {
      if (device case final described?) headers.addAll(await described);
      final cookies = _cookies;
      if (cookies != null) {
        if (op.method != 'GET' && op.method != 'HEAD') {
          headers['Origin'] = server.origin;
        }
        final previous = await cookies.load(uri);
        if (previous != null && previous.isNotEmpty) {
          headers['Cookie'] = previous;
        }
      }
      void check() {
        if (_closed || abort.isCompleted) {
          throw const ApiFailure(0, 'cancelled');
        }
      }

      check();
      final response = await _client.send(request);
      check();
      if (cookies != null) {
        final values = response.headersSplitValues['set-cookie'];
        if (values != null) await cookies.accept(uri, values);
      }
      final out = BytesBuilder(copy: false);
      await for (final chunk in response.stream) {
        check();
        if (out.length + chunk.length > limit) {
          throw const ApiFailure(502, 'response_too_large');
        }
        out.add(chunk);
        if (response.statusCode >= 200 &&
            response.statusCode < 300 &&
            onChunk?.call(chunk) == true) {
          break;
        }
      }
      check();
      answered(response.statusCode);
      final reply = Reply(
        response.statusCode,
        out.takeBytes(),
        type: response.headers['content-type'],
        headers: response.headers,
      );
      if (response.headers['wordperch-changed'] case final mark?) {
        onChanged?.call(mark);
      }
      if (reply.status >= 200 && reply.status < 300 ||
          allow.contains(reply.status)) {
        return reply;
      }
      String code = 'http_${reply.status}';
      int status = reply.status;
      try {
        final said = reply.object, value = said['because'] ?? said['code'];
        if (said['refused'] case final int refused) status = refused;
        if (value is String && RegExp(r'^[a-z0-9_]{1,80}$').hasMatch(value)) {
          code = value;
        }
      } on ApiFailure catch (_) {}
      final seconds = int.tryParse(reply.headers['retry-after'] ?? '');
      final failure = ApiFailure(
        status,
        code,
        wait: seconds == null ? null : Duration(seconds: seconds),
      );
      if (failure.signedOut) onUnauthorized?.call();
      throw failure;
    }

    try {
      return await send().timeout(
        requestTimeout ?? (archive == null ? timeout : uploadTimeout),
      );
    } on TimeoutException {
      if (!abort.isCompleted) abort.complete();
      answered(null);
      throw const ApiFailure(0, 'timeout');
    } on http.ClientException {
      if (!_closed && !abort.isCompleted) answered(null);
      throw ApiFailure(0, _closed ? 'cancelled' : 'network');
    } on Exception catch (problem) {
      if (!refusedSecurely(problem)) rethrow;
      answered(null);
      throw const ApiFailure(0, 'untrusted');
    } finally {
      _inFlight.remove(abort);
    }
  }

  Future<void> deleteProfile() async {
    if (isDisplay) throw const ApiFailure(403, 'reader_required');
    await call(Operation.readerDeleteProfile);
    await _cookies?.clear();
  }

  Future<void> forgetRevokedSession() async {
    await _cookies?.clear();
  }

  Future<void> signOut({bool everywhere = false}) async {
    await call(
      isDisplay
          ? Operation.disconnectDisplay
          : everywhere
          ? Operation.signOutEverywhere
          : Operation.signOut,
    );
    await _cookies?.clear();
  }

  Future<bool> leave(Duration patience) async {
    try {
      await call(
        isDisplay ? Operation.disconnectDisplay : Operation.signOut,
        allow: const {401},
        requestTimeout: patience,
      );
      return true;
    } on ApiFailure catch (_) {
      return false;
    }
  }

  final _talk = <VoiceChannel>{};
  Future<VoiceWire> openReaderVoice() async {
    if (isDisplay || _closed) throw const ApiFailure(403, 'reader_required');
    final uri = server.replace(
      pathSegments: [
        ...server.pathSegments.where((s) => s.isNotEmpty),
        ...WebSocketRoute.voiceLive.path.substring(1).split('/'),
      ],
    );
    late final VoiceChannel channel;
    channel = VoiceChannel(() => _talk.remove(channel));
    _talk.add(channel);
    try {
      final cookie = await _cookies?.load(uri);
      if (!channel.closed) {
        await connectVoice(channel, uri, cookie).timeout(timeout);
      }
      if (!channel.closed) return channel;
    } on Object {
      channel.close();
    }
    throw const ApiFailure(0, 'voice_unavailable');
  }

  void close() {
    _closed = true;
    for (final channel in _talk.toList()) {
      channel.close();
    }
    for (final token in _inFlight) {
      if (!token.isCompleted) token.complete();
    }
    _client.close();
  }
}
