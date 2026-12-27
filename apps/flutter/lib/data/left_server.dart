import 'dart:convert';

import 'package:crypto/crypto.dart';

import 'api.dart';
import 'native_session.dart';

class LeftServer {
  const LeftServer(this.vault, this.server, this.session);
  final CookieVault vault;
  final Uri server;
  final SessionCookies session;

  static final _session = RegExp(r'(?:^|; )wordperch-reader=([^;]+)');

  String get _key => '${server.origin}#left';

  Future<String?> _token() async {
    final cookies = await session.load(
      server.replace(path: '${server.path}/api/v2/auth/logout'),
    );
    return _session.firstMatch(cookies ?? '')?.group(1);
  }

  Future<void> remember() async {
    final token = await _token();
    if (token == null) return;
    final mark = sha256.convert(utf8.encode(token)).bytes;
    await vault.write(_key, base64Url.encode(mark).replaceAll('=', ''));
  }

  Future<Map<String, String>> headers() async {
    try {
      final mark = await vault.read(_key);
      if (mark == null) return const {};
      if (await _token() == null) return {'X-WordPerch-Left': mark};
      await vault.write(_key, null);
    } on Object catch (_) {}
    return const {};
  }
}
