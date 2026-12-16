part of 'api.dart';

/// One long-lived GET scoped to the same session as ordinary requests.
/// Cancellation interrupts a pending network read, including a server which
/// has stopped sending heartbeats.
extension TaskEvents on Api {
  Stream<Json> taskEvents(String reader, Completer<void> cancel) async* {
    if (_closed || cancel.isCompleted) return;
    final op = isDisplay
        ? forDisplay(Operation.followReaderAiTasks)
        : Operation.followReaderAiTasks;
    final uri = address(op);
    final request = http.AbortableRequest(
      'GET',
      uri,
      abortTrigger: cancel.future,
    )..followRedirects = false;
    if (!isDisplay) request.headers['X-WordPerch-Reader'] = reader;
    final cookies = _cookies;
    _inFlight.add(cancel);
    try {
      final session = await cookies?.load(uri);
      if (session != null && session.isNotEmpty) {
        request.headers['Cookie'] = session;
      }
      if (_closed || cancel.isCompleted) return;
      final response = await _client.send(request).timeout(timeout);
      if (_closed || cancel.isCompleted) return;
      if (response.statusCode != 200) {
        await response.stream.listen((_) {}).cancel();
        if (response.statusCode == 401) onUnauthorized?.call();
        throw ApiFailure(response.statusCode, 'activity_unavailable');
      }
      if (cookies != null) {
        final values = response.headersSplitValues['set-cookie'];
        if (values != null) await cookies.accept(uri, values);
      }
      await for (final event in decodeEvents(
        response.stream.timeout(const Duration(seconds: 90)),
      )) {
        if (_closed || cancel.isCompleted) return;
        yield event;
      }
    } finally {
      _inFlight.remove(cancel);
      if (!cancel.isCompleted) cancel.complete();
    }
  }
}

/// The Kotlin transport caps each UTF-8 JSON line at one MiB. Split on the
/// byte delimiter first, since network chunks can end halfway through a rune.
Stream<Json> decodeEvents(Stream<List<int>> chunks) async* {
  final buffer = BytesBuilder(copy: false);
  Json? parse() {
    if (buffer.isEmpty) return null;
    try {
      final event = jsonDecode(utf8.decode(buffer.takeBytes()));
      if (event is Json && event['type'] is String) return event;
    } on FormatException {
      /* Skip malformed events, as WordPerchClient does. */
    }
    return null;
  }

  await for (final chunk in chunks) {
    var start = 0;
    while (start < chunk.length) {
      final end = chunk.indexOf(10, start);
      final limit = end == -1 ? chunk.length : end;
      if (buffer.length + limit - start > 1024 * 1024) {
        throw const ApiFailure(502, 'response_too_large');
      }
      buffer.add(chunk.sublist(start, limit));
      if (end < 0) break;
      if (parse() case final event?) yield event;
      start = end + 1;
    }
  }
  if (parse() case final event?) yield event;
}
