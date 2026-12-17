part of 'api.dart';

/// The default cap on one line: the Kotlin transport caps each UTF-8 JSON
/// line at one MiB.
const _lineLimit = 1024 * 1024;

extension JsonLines on Api {
  /// A reply of JSON lines (`application/x-ndjson`), a line at a time, scoped
  /// to the same session as ordinary requests. The generated stream calls
  /// decode each line into its model.
  ///
  /// Blank lines are skipped. A read that stays silent for 90 seconds ends
  /// with a timeout, so a server that stops sending heartbeats is noticed.
  /// [requestTimeout] bounds the whole read, and [limit] the bytes of all its
  /// lines. Completing [cancellation], or cancelling the subscription, aborts
  /// the request. As with [Api.call], a timeout also completes
  /// [cancellation]; nothing else here does.
  Stream<Uint8List> lines(
    Operation op, {
    Map<String, String> path = const {},
    Map<String, String> query = const {},
    Object? body,
    String? reader,
    Completer<void>? cancellation,
    Duration? requestTimeout,
    int? lineLimit,
    int? limit,
  }) async* {
    if (_closed || cancellation?.isCompleted == true) {
      throw const ApiFailure(0, 'cancelled');
    }
    if (isDisplay) op = forDisplay(op);
    final uri = address(op, path: path, query: query);
    final abort = Completer<void>();
    void stop() {
      if (!abort.isCompleted) abort.complete();
    }

    void expire() {
      stop();
      if (cancellation != null && !cancellation.isCompleted) {
        cancellation.complete();
      }
    }

    unawaited(cancellation?.future.then((_) => stop()));
    var timedOut = false;
    void lapse() {
      timedOut = true;
      expire();
    }

    final deadline = requestTimeout == null
        ? null
        : Timer(requestTimeout, lapse);
    Timer? idle;
    void touch() {
      idle?.cancel();
      idle = Timer(const Duration(seconds: 90), lapse);
    }

    final request = http.AbortableRequest(
      op.method,
      uri,
      abortTrigger: abort.future,
    )..followRedirects = false;
    final headers = request.headers;
    if (body != null) {
      headers['content-type'] = 'application/json; charset=utf-8';
      request.bodyBytes = utf8.encode(jsonEncode(body));
    }
    if (reader != null && !isDisplay) headers['X-WordPerch-Reader'] = reader;
    void check() {
      if (timedOut) throw const ApiFailure(0, 'timeout');
      if (_closed || abort.isCompleted) {
        throw const ApiFailure(0, 'cancelled');
      }
    }

    _inFlight.add(abort);
    var read = 0;
    try {
      final cookies = _cookies;
      if (cookies != null) {
        if (op.method != 'GET' && op.method != 'HEAD') {
          headers['Origin'] = server.origin;
        }
        final session = await cookies.load(uri);
        if (session != null && session.isNotEmpty) {
          headers['Cookie'] = session;
        }
      }
      check();
      final sent = _client.send(request);
      final response = await (requestTimeout == null
          ? sent.timeout(timeout)
          : sent);
      check();
      if (cookies != null) {
        final values = response.headersSplitValues['set-cookie'];
        if (values != null) await cookies.accept(uri, values);
      }
      if (response.statusCode < 200 || response.statusCode >= 300) {
        final out = BytesBuilder(copy: false);
        await for (final chunk in response.stream) {
          if (out.length + chunk.length > 64 * 1024) break;
          out.add(chunk);
        }
        var code = 'http_${response.statusCode}';
        try {
          final value = Reply(
            response.statusCode,
            out.takeBytes(),
          ).object['code'];
          if (value is String && RegExp(r'^[a-z0-9_]{1,80}$').hasMatch(value)) {
            code = value;
          }
        } on ApiFailure {
          /* use the status for a non-JSON response */
        }
        if (response.statusCode == 401) onUnauthorized?.call();
        throw ApiFailure(response.statusCode, code);
      }
      touch();
      await for (final line in splitLines(
        response.stream.map((chunk) {
          touch();
          return chunk;
        }),
        lineLimit ?? _lineLimit,
      )) {
        check();
        read += line.length;
        if (limit != null && read > limit) {
          throw const ApiFailure(502, 'response_too_large');
        }
        yield line;
      }
      check();
    } on TimeoutException {
      expire();
      throw const ApiFailure(0, 'timeout');
    } on http.ClientException {
      if (timedOut) throw const ApiFailure(0, 'timeout');
      throw ApiFailure(
        0,
        _closed || abort.isCompleted ? 'cancelled' : 'network',
      );
    } finally {
      deadline?.cancel();
      idle?.cancel();
      _inFlight.remove(abort);
      stop();
    }
  }
}

/// Splits a byte stream into lines without their newline, skipping blank
/// ones. It splits on the byte delimiter first, since network chunks can end
/// halfway through a rune; a line longer than [limit] bytes is a failure.
Stream<Uint8List> splitLines(
  Stream<List<int>> chunks, [
  int limit = _lineLimit,
]) async* {
  final buffer = BytesBuilder(copy: false);
  Uint8List? take() {
    final line = buffer.takeBytes();
    for (final byte in line) {
      if (byte != 32 && (byte < 9 || byte > 13)) return line;
    }
    return null;
  }

  await for (final chunk in chunks) {
    var start = 0;
    while (start < chunk.length) {
      final end = chunk.indexOf(10, start);
      final stop = end == -1 ? chunk.length : end;
      if (buffer.length + stop - start > limit) {
        throw const ApiFailure(502, 'line_too_large');
      }
      buffer.add(chunk.sublist(start, stop));
      if (end < 0) break;
      if (take() case final line?) yield line;
      start = end + 1;
    }
  }
  if (take() case final line?) yield line;
}
