import 'dart:js_interop';
import 'dart:js_interop_unsafe';

import 'package:web/web.dart' as web;

import 'api.dart';

@JS('PublicKeyCredential')
external JSObject? get _credential;

@JS('PublicKeyCredential.parseCreationOptionsFromJSON')
external web.PublicKeyCredentialCreationOptions _creation(JSObject json);

@JS('PublicKeyCredential.parseRequestOptionsFromJSON')
external web.PublicKeyCredentialRequestOptions _request(JSObject json);

extension type _Response(JSObject value) implements JSObject {
  external JSObject toJSON();
}

bool supportsPasskeys(Uri server) {
  final type = _credential;
  if (!web.window.isSecureContext ||
      server.origin != Uri.base.origin ||
      type == null ||
      server.host.contains(':') ||
      RegExp(r'^[\d.]+$').hasMatch(server.host)) {
    return false;
  }
  return type.has('parseCreationOptionsFromJSON') &&
      type.has('parseRequestOptionsFromJSON') &&
      type.getProperty<JSObject>('prototype'.toJS).has('toJSON');
}

Future<Json> usePasskey(
  Uri server,
  Json options, {
  required bool create,
}) async {
  if (!supportsPasskeys(server)) throw UnsupportedError('Passkeys unavailable');
  final parsed = options.jsify()! as JSObject;
  final credentials = web.window.navigator.credentials;
  final result = create
      ? await credentials
            .create(web.CredentialCreationOptions(publicKey: _creation(parsed)))
            .toDart
      : await credentials
            .get(web.CredentialRequestOptions(publicKey: _request(parsed)))
            .toDart;
  if (result == null) throw StateError('No passkey');
  return Map<String, dynamic>.from(
    _Response(result).toJSON().dartify()! as Map,
  );
}
