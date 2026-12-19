import 'dart:convert';

import 'api.dart';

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
