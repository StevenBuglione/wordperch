import 'dart:convert';
import 'dart:io';

import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/calls.g.dart';

/// Decodes every recorded exchange (WORDPERCH_WIRE_LOG, one JSON object per line with method, path,
/// status and body, and line for one line of a JSON-lines reply) with the generated model for its operation, so the contract and the strict models
/// are checked against what the server really sends.
///
/// Run `dart run tool/wire_check.dart LOG...`.
void main(List<String> logs) {
  var checked = 0;
  final failures = <String, String>{};
  final unknown = <String>{};
  for (final log in logs) {
    for (final line in File(log).readAsLinesSync()) {
      if (line.trim().isEmpty) continue;
      final record = jsonDecode(line) as Map<String, dynamic>;
      final method = record['method'] as String;
      final status = record['status'] as int;
      var path = record['path'] as String;
      final api = path.indexOf('/api/v2/');
      if (api < 0) continue;
      path = path.substring(api);
      final operation = operationFor(method, path);
      if (operation == null) {
        unknown.add('$method $path');
        continue;
      }
      if (!record.containsKey('body')) continue;
      checked++;
      try {
        if (record['line'] == true) {
          decodeStreamLine(operation, record['body']);
        } else {
          decodeReply(operation, status, record['body']);
        }
      } on Object catch (error) {
        failures.putIfAbsent('${operation.name} $status', () => '$error');
      }
    }
  }
  for (final route in unknown) {
    stderr.writeln('wire: not in the contract: $route');
  }
  for (final failure in failures.entries) {
    stderr.writeln('wire: ${failure.key}: ${failure.value}');
  }
  stdout.writeln(
    'wire: decoded $checked replies; ${failures.length} operations disagree with the contract',
  );
  if (failures.isNotEmpty || unknown.isNotEmpty) exitCode = 1;
}
