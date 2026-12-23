import '../data/api/models.g.dart';

String problemText(ServerProblemDetail found) {
  final problem = found.problem;
  String at(int milliseconds) => DateTime.fromMillisecondsSinceEpoch(
    milliseconds,
    isUtc: true,
  ).toIso8601String();
  return [
    problem.text,
    'First: ${at(problem.first)}',
    'Last: ${at(problem.last)}',
    'Count: ${problem.count}',
    if (found.model case final model?) 'Device: $model',
    if (found.system case final system?) 'System: $system',
    if (found.appVersion case final version?) 'App: $version',
    'Server: ${found.serverVersion}',
    'Codes:',
    for (final code in found.codes) '  ${code.code} × ${code.count}',
    if (found.places.isNotEmpty) 'Where:',
    for (final place in found.places) '  $place',
    if (found.before.isNotEmpty) 'Before it:',
    for (final step in found.before)
      '  ${at(step.at)}  ${step.text}  [${step.code}]',
  ].join('\n');
}
