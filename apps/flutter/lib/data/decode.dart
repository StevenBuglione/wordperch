import 'dart:convert';

import 'api.dart';

/// Decodes a reply with a generated model, the way `ApiCalls` does, for the
/// calls that need a transport option its typed methods don't take (a surface,
/// an idempotency key, a revision or a status to allow).
extension DecodeReply on Reply {
  T decode<T>(T Function(Json json) fromJson) {
    try {
      return fromJson(jsonDecode(utf8.decode(bytes)) as Json);
    } on FormatException {
      throw const ApiFailure(502, 'invalid_response');
    } on TypeError {
      throw const ApiFailure(502, 'invalid_response');
    }
  }
}
