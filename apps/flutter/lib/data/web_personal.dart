import 'dart:async';
import 'dart:convert';
import 'dart:js_interop';
import 'package:web/web.dart' as web;
import 'personal.dart';

const _prefix = '#/settings/intelligence?personal=';
final _offer = RegExp(
  r'^([0-9]{1,5})[.]([a-zA-Z0-9_-]{43})(?:[.](reader|sample))?$',
);

/// Consume the one-time fragment before routing. Only a top-level loopback
/// tab opened by WordPerch Personal can attach to its companion process.
PersonalAccounts? takePersonal() {
  final window = web.window;
  final location = window.location;
  final fragment = location.hash;
  if (!fragment.startsWith(_prefix)) return null;
  window.history.replaceState(
    window.history.state,
    '',
    '${location.pathname}#/settings/intelligence',
  );
  if (window != window.top ||
      location.hostname != '127.0.0.1' ||
      location.protocol != 'http:') {
    return null;
  }
  final match = _offer.firstMatch(fragment.substring(_prefix.length));
  if (match == null) return null;
  final port = int.parse(match[1]!);
  if (port < 1 || port > 65535) return null;
  final access = _send(port, 'attach', match[2]!, const {});
  final sample = match[3] == 'sample';
  return PersonalAccounts(
    (path, request) async {
      final tab = await access;
      if (tab == null || !RegExp(r'^[A-Za-z0-9_-]{43}$').hasMatch(tab)) {
        return null;
      }
      return _send(port, path, tab, request);
    },
    sampleOnly: sample,
    passages: match[3] == 'reader',
    supported: sample
        ? const {PersonalProvider.chatgpt}
        : PersonalProvider.values.toSet(),
  );
}

Future<String?> _send(
  int port,
  String path,
  String ticket,
  Map<String, Object> request,
) async {
  if (!const {'attach', 'account', 'passage'}.contains(path)) return null;
  final controller = web.AbortController();
  final timer = Timer(
    Duration(seconds: path == 'attach' ? 6 : 240),
    () => controller.abort(),
  );
  try {
    final response = await web.window
        .fetch(
          'http://127.0.0.1:$port/$path'.toJS,
          web.RequestInit(
            method: 'POST',
            body: jsonEncode(request).toJS,
            cache: 'no-store',
            credentials: 'omit',
            signal: controller.signal,
            referrerPolicy: 'no-referrer',
            redirect: 'error',
            headers: web.Headers()
              ..set('Content-Type', 'application/json')
              ..set('X-WordPerch-Tab', ticket),
          ),
        )
        .toDart;
    if (!response.ok) return null;
    return (await response.text().toDart).toDart;
  } on Object {
    return null;
  } finally {
    timer.cancel();
  }
}
