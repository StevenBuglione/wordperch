import 'dart:convert';
import 'dart:io';

import 'package:http/http.dart' as http;

/// An HTTP client that appends each JSON reply to WORDPERCH_WIRE_LOG (when set) for tool/wire_check.dart.
class WireRecorder extends http.BaseClient {
  WireRecorder(this._inner) : _log = Platform.environment['WORDPERCH_WIRE_LOG'];
  final http.Client _inner;
  final String? _log;

  @override
  Future<http.StreamedResponse> send(http.BaseRequest request) async {
    final response = await _inner.send(request);
    final log = _log;
    final type = response.headers['content-type'] ?? '';
    if (log == null || !type.startsWith('application/json')) return response;
    final bytes = await response.stream.toBytes();
    Object? body;
    try {
      body = jsonDecode(utf8.decode(bytes));
    } on FormatException {
      body = null;
    }
    File(log).writeAsStringSync(
      '${jsonEncode({'method': request.method, 'path': request.url.path, 'status': response.statusCode, 'body': body})}\n',
      mode: FileMode.append,
    );
    return http.StreamedResponse(
      Stream.value(bytes),
      response.statusCode,
      contentLength: bytes.length,
      request: response.request,
      headers: response.headers,
      isRedirect: response.isRedirect,
      persistentConnection: response.persistentConnection,
      reasonPhrase: response.reasonPhrase,
    );
  }

  @override
  void close() => _inner.close();
}
