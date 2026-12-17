import 'dart:convert';
import 'dart:io';
import 'api.dart';

/// Implement with platform-protected storage. The key is per server origin.
/// The application never handles an upstream provider session here.
abstract interface class CookieVault {
  Future<String?> read(String origin);
  Future<void> write(String origin, String? value);
}

typedef _Entry = ({
  String name,
  String value,
  String path,
  bool secure,
  int? expires,
});

class NativeSession implements SessionCookies {
  NativeSession(this.origin, this.vault);
  final String origin;
  final CookieVault vault;
  final _items = <(String, String), _Entry>{};
  Future<void>? _ready;
  Future<void> _writes = Future.value();

  Future<void> _restore() async {
    final saved = await vault.read(origin);
    if (saved == null) return;
    try {
      for (final c in (jsonDecode(saved) as List).cast<Json>()) {
        if (c['domain'] != Uri.parse(origin).host) continue;
        final name = c['name'] as String,
            path = c['path'] as String,
            value = c['value'] as String;
        Cookie(name, value);
        _items[(name, path)] = (
          name: name,
          value: value,
          path: path,
          secure: c['secure'] as bool,
          expires: c['expires'] as int?,
        );
      }
    } on Object {
      _items.clear();
      await vault.write(origin, null);
    }
  }

  Future<void> _save() {
    final value = _items.isEmpty
        ? null
        : jsonEncode([
            for (final c in _items.values)
              {
                'name': c.name,
                'value': c.value,
                'path': c.path,
                'secure': c.secure,
                'expires': c.expires,
                'domain': Uri.parse(origin).host,
              },
          ]);
    final result = _writes.then((_) => vault.write(origin, value));
    _writes = result.catchError((Object _) {});
    return result;
  }

  @override
  Future<String?> load(Uri address) async {
    if (address.origin != origin) return null;
    await (_ready ??= _restore());
    final now = DateTime.now().millisecondsSinceEpoch;
    final applicable =
        _items.values
            .where(
              (c) =>
                  (c.expires == null || c.expires! > now) &&
                  (!c.secure || address.scheme == 'https') &&
                  (address.path == c.path ||
                      address.path.startsWith(
                        c.path.endsWith('/') ? c.path : '${c.path}/',
                      )),
            )
            .toList()
          ..sort((a, b) => b.path.length.compareTo(a.path.length));
    return applicable.isEmpty
        ? null
        : applicable.map((c) => '${c.name}=${c.value}').join('; ');
  }

  @override
  Future<void> accept(Uri address, List<String> cookies) async {
    if (address.origin != origin || cookies.isEmpty) return;
    await (_ready ??= _restore());
    final now = DateTime.now().millisecondsSinceEpoch;
    for (final text in cookies) {
      final Cookie cookie;
      try {
        cookie = Cookie.fromSetCookieValue(text);
      } on FormatException {
        continue;
      }
      final domain = cookie.domain
          ?.replaceFirst(RegExp(r'^\.+'), '')
          .toLowerCase();
      if (domain != null && domain != address.host ||
          cookie.secure && address.scheme != 'https') {
        continue;
      }
      final path = cookie.path?.startsWith('/') == true ? cookie.path! : '/';
      final key = (cookie.name, path);
      final expires = cookie.maxAge == null
          ? cookie.expires?.millisecondsSinceEpoch
          : now + 1000 * cookie.maxAge!;
      if (cookie.value.isEmpty || expires != null && expires <= now) {
        _items.remove(key);
        continue;
      }
      _items[key] = (
        name: cookie.name,
        value: cookie.value,
        path: path,
        secure: cookie.secure,
        expires: expires,
      );
    }
    await _save();
  }

  @override
  Future<void> clear() async {
    await (_ready ??= _restore());
    _items.clear();
    await _save();
  }
}
