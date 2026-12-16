import 'package:http/http.dart' as http;
import '../data/reader_link.dart';
import 'dart:convert';
import 'package:crypto/crypto.dart';
import 'package:flutter/services.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import '../data/native_session.dart';
import '../data/api.dart';

/// A person can enter the short host printed on the connect screen. Stored
/// addresses and cookie origins still require an explicit, validated scheme.
Uri enteredServer(
  String input, {
  bool allowLoopback = false,
  bool tvForward = false,
}) {
  final value = input.trim();
  if (value.isEmpty ||
      RegExp(r'[\s\\]').hasMatch(value) ||
      value.startsWith('/') ||
      value.contains('@')) {
    throw const FormatException('Invalid server address');
  }
  return normalizeServer(
    value.contains('://') ? value : 'https://$value',
    allowLoopback: allowLoopback,
    tvForward: tvForward,
  );
}

Uri normalizeServer(
  String input, {
  bool allowLoopback = false,
  bool tvForward = false,
}) {
  final server = Uri.tryParse(input.trim());
  const error = FormatException('Enter a secure WordPerch server address.');
  if (server == null ||
      server.host.isEmpty ||
      !server.hasAuthority ||
      server.userInfo.isNotEmpty ||
      server.hasQuery ||
      server.hasFragment) {
    throw error;
  }
  if (server.scheme != 'https') {
    final local = const {'127.0.0.1', 'localhost'}.contains(server.host);
    final permitted =
        (tvForward && local) ||
        (allowLoopback && (local || server.host == '::1'));
    if (server.scheme != 'http' || !permitted) throw error;
  }
  final path = server.pathSegments.where((v) => v.isNotEmpty).toList();
  if (path.isNotEmpty && path.last == 'reader') path.removeLast();
  if (path.any((part) => !RegExp(r'^[A-Za-z0-9_-]+$').hasMatch(part))) {
    throw error;
  }
  return server.replace(pathSegments: path);
}

/// Before choosing a server, perform the same public checks on every device.
/// No cookie source, account bridge or display session participates. A display
/// must still use the restricted operation set after pairing.
Future<String?> setupLink(Uri address, http.Client transport) async {
  final probe = Api(address, client: transport);
  try {
    final state = (await probe.get(Operation.setupStatus))['state'];
    if (state != 'owner_exists' && state != 'claim_required') {
      throw const ApiFailure(502, 'invalid_response');
    }
    if (state == 'owner_exists') {
      final caps = await probe.get(Operation.capabilities);
      if (caps['apiMajor'] != 2 || caps['libraryConfigured'] is! bool) {
        throw const ApiFailure(502, 'invalid_response');
      }
      if (caps['libraryConfigured'] == true) return null;
    }
    return readerLink(probe, fragment: '/setup').toString();
  } finally {
    probe.close();
  }
}

class Vault implements CookieVault {
  Vault();
  // iOS Keychain items can outlive an uninstall. Scope the lookup to the
  // current installation's preferences, which are removed with the app.
  late final Future<String> _prefix =
      defaultTargetPlatform == TargetPlatform.iOS
      ? const MethodChannel(
          'wordperch/installation',
        ).invokeMethod<String>('namespace').then((v) => v!)
      : Future.value('');
  static const _storage = FlutterSecureStorage();
  Future<String> _key(String origin) async =>
      'wordperch.v2.${sha256.convert(utf8.encode((await _prefix) + origin))}';
  @override
  Future<String?> read(String origin) async =>
      _storage.read(key: await _key(origin));
  @override
  Future<void> write(String origin, String? value) async => value == null
      ? _storage.delete(key: await _key(origin))
      : _storage.write(key: await _key(origin), value: value);
}

typedef Installation = ({Uri? server, bool tv});

class Installations {
  const Installations(
    this.vault, {
    this.channel = const MethodChannel('wordperch/installation'),
    this.allowLoopback = false,
    this.householdTv = false,
  });
  final MethodChannel channel;
  final CookieVault vault;
  final bool allowLoopback;
  // Only the separately built TV client may reuse the paired local forward.
  // Never let a stored URL or a phone turn this on.
  final bool householdTv;
  Uri entered(String input, {required bool tv}) => enteredServer(
    input,
    allowLoopback: allowLoopback,
    tvForward: householdTv && tv,
  );
  Uri _restored(String input, bool tv) => normalizeServer(
    input,
    allowLoopback: allowLoopback,
    tvForward: householdTv && tv,
  );
  static const _last = 'last-server';
  Future<void> remember(Uri? server) =>
      vault.write(_last, server?.toString() ?? '');
  Future<Uri?> savedServer() async {
    final saved = await vault.read(_last);
    if (saved == null || saved.isEmpty) return null;
    return normalizeServer(saved, allowLoopback: allowLoopback);
  }

  Future<Installation> restore() async {
    final state = await channel.invokeMapMethod<String, Object?>(
      'installation',
    );
    final previous = state?['server'] as String?;
    final tv = state?['tv'] == true;
    final saved = await vault.read(_last);
    final raw = state?['cookies'] as String?;
    final transferred = state?['transferred'] == true;
    if (transferred && raw == null) {
      // A rollback cleared the old cookie jar (sign out / forget server).
      // Consume the event only after invalidating the protected session.
      if (saved != null && saved.isNotEmpty) {
        await vault.write(_restored(saved, tv).origin, null);
      }
      await vault.write(_last, previous ?? '');
      await _finish(previous, null);
    }
    final returned = transferred && raw != '[]';
    final address = returned ? previous : saved ?? previous;
    if (address == null || address.isEmpty) return (server: null, tv: tv);
    final Uri server;
    try {
      server = _restored(address, tv);
    } on FormatException {
      return (server: null, tv: tv);
    }
    if (raw != null && previous != null && previous == address) {
      final validated = validatedCookies(raw, server);
      if (validated != null) {
        // A newly written legacy jar after rollback supersedes the old
        // encrypted copy. Never merge sessions from two different readers.
        await vault.write(server.origin, validated);
        if (await vault.read(server.origin) != validated) {
          throw StateError('Session migration could not be verified.');
        }
        await vault.write(_last, address);
        if (await vault.read(_last) != address) {
          throw StateError('Server address could not be verified.');
        }
        await _finish(previous, raw);
      }
    }
    return (server: server, tv: tv);
  }

  Future<void> _finish(String? previous, String? raw) async {
    final removed = await channel.invokeMethod<bool>('finishImport', {
      'server': previous,
      'cookies': raw,
    });
    if (removed != true) throw StateError('The previous installation changed.');
  }
}

String? validatedCookies(String value, Uri server) {
  try {
    final parsed = (jsonDecode(value) as List).cast<Json>();
    if (parsed.isEmpty) return null;
    for (final c in parsed) {
      if (c['domain'] != server.host ||
          !const {
            'wordperch-reader',
            'wordperch-display',
          }.contains(c['name']) ||
          c['secure'] is! bool ||
          c['secure'] == true && server.scheme != 'https' ||
          c['value'] is! String ||
          !RegExp(r'^[A-Za-z0-9_=.~-]+$').hasMatch(c['value'] as String) ||
          (c['path'] != '/' && c['path'] != server.path) ||
          c['expires'] != null && c['expires'] is! int) {
        return null;
      }
    }
    return jsonEncode(parsed.toList());
  } on Object {
    return null;
  }
}
