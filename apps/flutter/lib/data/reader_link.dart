import 'api.dart';

Uri readerPage(Uri server, {Map<String, String>? query, String? fragment}) =>
    server.replace(
      pathSegments: [
        ...server.pathSegments.where((e) => e.isNotEmpty),
        'reader',
        '',
      ],
      queryParameters: query,
      fragment: fragment,
    );

Uri readerLink(Api api, {Map<String, String>? query, String? fragment}) =>
    readerPage(api.server, query: query, fragment: fragment);

String invitationUrl(Api api, String code) =>
    readerLink(api, query: {'invite': code}).toString();

String accountInvitationUrl(Api api, String code) =>
    readerLink(api, fragment: '/join?invite=wp-$code').toString();

String? accountCode(String? invitation) {
  if (invitation == null ||
      !RegExp(r'^wp-[a-zA-Z0-9_-]{43}$').hasMatch(invitation)) {
    return null;
  }
  return invitation.substring(3);
}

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
    } on Object catch (_) {}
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
    } on Object catch (_) {}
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
