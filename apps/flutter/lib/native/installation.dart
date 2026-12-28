import 'dart:convert';

import 'package:crypto/crypto.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:http/http.dart' as http;

import '../data/access.dart';
import '../data/api.dart';
import '../data/native_session.dart';
import '../data/reader_link.dart';
import '../domain/setup_plan.dart';
import 'tv_vault.dart';

typedef Destination = ({Uri server, String? invitation, String? setupCode});

String typedAddress(String input) {
  final tidy = input
      .replaceAll(RegExp('[\u200b-\u200d\u2060\ufeff]'), '')
      .trim()
      .replaceAllMapped(RegExp(r'\s*([.:/])\s*'), (part) => part[1]!);
  if (tidy.isEmpty || tidy.startsWith('/')) return tidy;
  final whole = tidy.contains('://') ? tidy : 'https://$tidy';
  final uri = Uri.tryParse(whole);
  if (uri == null) return whole;
  final route = Uri.tryParse(uri.fragment);
  final asked = route?.queryParameters.keys ?? const <String>[];
  final special = asked.contains('invite') || asked.contains('code');
  final parts = uri.pathSegments;
  final reader = parts.indexOf('reader');
  if (special || !uri.hasFragment && reader < 0) return whole;
  return Uri(
    scheme: uri.scheme,
    userInfo: uri.userInfo,
    host: uri.host,
    port: uri.hasPort ? uri.port : null,
    pathSegments: reader < 0 ? parts : [...parts.take(reader), 'reader', ''],
  ).toString();
}

Destination enteredDestination(
  String entry, {
  required bool tv,
  required Installations installations,
}) {
  if (entry.contains(r'\')) {
    throw const FormatException('Invalid server address');
  }
  final input = tv ? entry : typedAddress(entry);
  final uri = Uri.tryParse(input.trim());
  if (uri == null || !uri.hasFragment) {
    return (
      server: installations.entered(input, tv: tv),
      invitation: null,
      setupCode: null,
    );
  }
  final page = uri.removeFragment().toString();
  if (setupLinkCode(input) case final code? when !tv) {
    return (
      server: installations.entered(page, tv: false),
      invitation: null,
      setupCode: code,
    );
  }
  final route = Uri.tryParse(uri.fragment);
  final code = route?.queryParameters['invite'];
  if (tv ||
      uri.scheme != 'https' ||
      !uri.path.endsWith('/reader/') ||
      route?.path != '/join' ||
      route?.hasAuthority == true ||
      route?.hasScheme == true ||
      route?.hasFragment == true ||
      route?.queryParametersAll.length != 1 ||
      route?.queryParametersAll['invite']?.length != 1 ||
      accountCode(code) == null) {
    throw const FormatException('Invalid invitation');
  }
  return (
    server: installations.entered(page, tv: false),
    invitation: code,
    setupCode: null,
  );
}

typedef ScannedCode = ({Destination? destination, bool insecure});

const _longestCode = 2048;

ScannedCode scannedCode(String text, {required Installations installations}) {
  const refused = (destination: null, insecure: false);
  final input = text.trim();
  if (input.isEmpty ||
      input.length > _longestCode ||
      RegExp(r'[^\x21-\x7e]|[@%\\]').hasMatch(input)) {
    return refused;
  }
  final uri = Uri.tryParse(input);
  if (uri == null ||
      uri.host.isEmpty ||
      uri.hasQuery ||
      !const {'http', 'https'}.contains(uri.scheme) ||
      !RegExp(r'/reader/?$').hasMatch(uri.path)) {
    return refused;
  }
  if (uri.scheme == 'http') return (destination: null, insecure: true);
  final route = Uri.tryParse(uri.fragment);
  if (route == null ||
      route.hasScheme ||
      route.hasAuthority ||
      route.hasFragment ||
      uri.fragment.isNotEmpty && !uri.fragment.startsWith('/')) {
    return refused;
  }
  final asked = route.queryParametersAll;
  if (route.hasQuery) {
    final expected = switch (route.path) {
      '/setup' => 'code',
      '/join' => 'invite',
      _ => null,
    };
    if (asked.length != 1 || asked[expected]?.length != 1) return refused;
  }
  try {
    return (
      destination: enteredDestination(
        route.hasQuery ? input : uri.removeFragment().toString(),
        tv: false,
        installations: installations,
      ),
      insecure: false,
    );
  } on FormatException {
    return refused;
  }
}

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

Future<String?> serverNamed(Uri address, http.Client transport) async {
  final probe = Api(address, client: transport);
  try {
    return await libraryName(probe);
  } on Object catch (_) {
    return null;
  } finally {
    probe.close();
  }
}

enum ServerState { fresh, unfinished, ready }

Future<ServerState> serverState(Uri address, http.Client transport) async {
  final probe = Api(address, client: transport);
  try {
    final state = (await probe.get(Operation.setupStatus))['state'];
    if (state == 'claim_required') return ServerState.fresh;
    if (state != 'owner_exists') {
      throw const ApiFailure(502, 'invalid_response');
    }
    final caps = await probe.get(Operation.capabilities);
    if (caps['apiMajor'] != 2 || caps['libraryConfigured'] is! bool) {
      throw const ApiFailure(502, 'invalid_response');
    }
    return caps['libraryConfigured'] == true
        ? ServerState.ready
        : ServerState.unfinished;
  } finally {
    probe.close();
  }
}

class Vault implements Compartment {
  Vault({this.careful = false, this.name});
  final bool careful;
  final String? name;
  static const _host = MethodChannel('wordperch/installation');
  late final Future<String> _prefix =
      defaultTargetPlatform == TargetPlatform.iOS
      ? _host.invokeMethod<String>('namespace').then((v) => v!)
      : Future.value('');
  late final _storage = FlutterSecureStorage(
    aOptions: AndroidOptions(resetOnError: !careful, storageNamespace: name),
  );
  Future<String> _key(String origin) async =>
      'wordperch.v2.${sha256.convert(utf8.encode((await _prefix) + origin))}';
  @override
  Future<String?> read(String origin) async =>
      _storage.read(key: await _key(origin));
  @override
  Future<void> write(String origin, String? value) async {
    final key = await _key(origin);
    await (value == null
        ? _storage.delete(key: key)
        : _storage.write(key: key, value: value));
    await _reachTheDisk();
  }

  @override
  Future<Map<String, String>> all() => _storage.readAll();
  @override
  Future<void> add(String origin, Map<String, String> others) async {
    final here = await all();
    final own = await _key(origin);
    for (final MapEntry(:key, :value) in others.entries) {
      if (key != own && !here.containsKey(key)) {
        await _storage.write(key: key, value: value);
      }
    }
    await _reachTheDisk();
  }

  @override
  Future<void> clear() async {
    await _storage.deleteAll();
    await _reachTheDisk();
  }

  Future<void> _reachTheDisk() async {
    if (defaultTargetPlatform != TargetPlatform.android) return;
    try {
      await _host.invokeMethod<void>('settleSecrets', name);
    } on PlatformException catch (_) {
    } on MissingPluginException catch (_) {}
  }
}

class DeviceVault implements FragileVault {
  DeviceVault({this.channel = const MethodChannel('wordperch/installation')});
  final MethodChannel channel;
  late final Future<CookieVault> _inner = _choose();
  TvVault? _tv;

  Future<CookieVault> _choose() async {
    if (defaultTargetPlatform != TargetPlatform.android) return Vault();
    final Map<String, Object?>? state;
    try {
      state = await channel.invokeMapMethod<String, Object?>('installation');
    } on PlatformException catch (_) {
      return Vault();
    } on MissingPluginException catch (_) {
      return Vault();
    }
    if (state?['tv'] != true) return Vault();
    return _tv = await TvVault.open(
      (name) => Vault(careful: true, name: name),
      channel,
      kept: state?['kept'] as String?,
    );
  }

  @override
  bool lost(String key) => _tv?.lost(key) ?? false;
  @override
  Future<String?> read(String key) async => (await _inner).read(key);
  @override
  Future<void> write(String key, String? value) async =>
      (await _inner).write(key, value);
  Future<void> clear() async {
    await _inner;
    await (_tv?.clear() ?? Vault().clear());
  }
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
  static const _last = lastServer;
  static const patience = Duration(seconds: 20);
  bool lost(String key) => switch (vault) {
    final FragileVault fragile => fragile.lost(key),
    _ => false,
  };
  Future<void> remember(Uri? server) =>
      vault.write(_last, server?.toString() ?? '').timeout(patience);
  Future<Uri?> savedServer() async {
    final saved = await vault.read(_last);
    if (saved == null || saved.isEmpty) return null;
    return normalizeServer(saved, allowLoopback: allowLoopback);
  }

  Future<Installation> restore() => _restore().timeout(patience);

  Future<Installation> _restore() async {
    final state = await channel.invokeMapMethod<String, Object?>(
      'installation',
    );
    final previous = state?['server'] as String?;
    final tv = state?['tv'] == true;
    final saved = await vault.read(_last);
    final raw = state?['cookies'] as String?;
    final transferred = state?['transferred'] == true;
    if (transferred && raw == null) {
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
