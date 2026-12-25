import 'dart:convert';
import 'dart:io';

import 'package:uuid/uuid.dart';
import 'package:wordperch_playground/data/api.dart';

final _schemas =
    ((jsonDecode(
                  File(
                    '../../contracts/v2/setup.openapi.json',
                  ).readAsStringSync(),
                )
                as Json)['components']
            as Json)['schemas']
        as Json;

String? contractFault(String name, Json body) {
  final schema = _schemas[name] as Json;
  final fields = schema['properties'] as Json;
  for (final field in schema['required'] as List? ?? const []) {
    if (!body.containsKey(field)) return '$field is missing';
  }
  for (final MapEntry(:key, :value) in body.entries) {
    final rule = fields[key] as Json?;
    if (rule == null) return '$key is not in the contract';
    if (rule['format'] == 'uuid' &&
        (value is! String ||
            value != value.toLowerCase() ||
            !Uuid.isValidUUID(fromString: value))) {
      return '$key is not a UUID';
    }
  }
  return null;
}
