import 'wire_values.dart';

List<Json> keptPictures(Json message) => [
  for (final page in parts(message, 'moments')) ...items(page, 'items'),
  for (final card in parts(message, 'card'))
    if (card case {'kind': 'picture', 'data': final Map<dynamic, dynamic> data})
      data.cast<String, dynamic>(),
];

Iterable<Json> parts(Json message, String type) =>
    items(message, 'parts').where((p) => p['type'] == type);
String bodyText(Json message) => parts(message, 'text')
    .map((p) => p['text'])
    .whereType<String>()
    .join(message['role'] == 'reader' ? '\n' : '\n\n');
String copiedText(Json message) => items(message, 'parts')
    .map(
      (part) => switch (part) {
        {'type': 'text', 'text': final String text} => text,
        {
          'type': 'card',
          'kind': 'picture' || 'helper-change',
          'data': {'plain': final String plain},
        } =>
          plain,
        _ => '',
      },
    )
    .where((words) => words.trim().isNotEmpty)
    .join('\n\n');
List<String> suggestions(Json message) =>
    (parts(message, 'followups').firstOrNull?['items'] as List? ?? const [])
        .whereType<String>()
        .take(3)
        .toList();
String? questionBefore(List<Json> turns, int index) {
  if (index <= 0 || turns[index - 1]['role'] != 'reader') return null;
  return parts(turns[index - 1], 'text').firstOrNull?['text'] as String?;
}
