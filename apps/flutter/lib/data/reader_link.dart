import 'api.dart';

Uri readerLink(Api api, {Map<String, String>? query, String? fragment}) =>
    api.server.replace(
      pathSegments: [
        ...api.server.pathSegments.where((e) => e.isNotEmpty),
        'reader',
        '',
      ],
      queryParameters: query,
      fragment: fragment,
    );

String invitationUrl(Api api, String code) =>
    readerLink(api, query: {'invite': code}).toString();

/// Match the ten-minute window and record format used by the Wasm client.
/// Never store the TV's exchange proof in the approving browser.
class PairLink {
  PairLink({required this.read, required this.write, required this.clock});
  final String? Function() read;
  final void Function(String?) write;
  final int Function() clock;
  static final _code = RegExp(r'^[A-Za-z0-9-]{4,16}$');
  String? _fallback;
  void _update(String? entry) {
    _fallback = entry;
    try {
      write(entry);
    } catch (_) {
      /* Disabled storage. Keep this tab usable. */
    }
  }

  bool receive(String? raw) {
    final code = raw?.trim();
    if (code != null && _code.hasMatch(code)) {
      _update('$code ${clock()}');
      return true;
    }
    String? kept;
    try {
      kept = read();
    } catch (_) {}
    _fallback = kept;
    if (_current() == null) {
      if (kept != null) _update(null);
      return false;
    }
    return true;
  }

  String? _current() {
    final parts = _fallback?.split(' ');
    if (parts == null || parts.length != 2 || !_code.hasMatch(parts.first)) {
      return null;
    }
    final issued = int.tryParse(parts.last);
    if (issued == null) return null;
    final age = clock() - issued;
    return age >= 0 && age <= 600 ? parts.first : null;
  }

  String? take() {
    final code = _current();
    if (_fallback != null) _update(null);
    return code;
  }
}
