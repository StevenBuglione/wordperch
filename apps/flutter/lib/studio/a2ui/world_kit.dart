import 'agent.dart';
import 'scenes.dart';
import 'story_data.dart';

const worldPage = Scenes.page;

final secondBook = Uri.base.queryParameters['book'] == '2';

T oneOf<T>(T first, T second) => secondBook ? second : first;

Message worldRoot(
  List<String> children, {
  String cover = draculaCover,
  List<String> dock = const [],
}) =>
    part('root', 'Page', {'cover': cover, 'children': children, 'dock': dock});

Message worldTitle(String text) => part('title', 'Heading', {'text': text});

Message worldAsk({String hint = 'Change it, or ask why'}) =>
    part('ask', 'AskBar', {
      'items': at('/items'),
      'hint': hint,
      'said': at('/said'),
      'onAsk': event('reshape', {'text': at('/said')}),
    });

Message worldRail(List<Object?> rows, String path) {
  final steps = rows.cast<Map<String, Object?>>();
  return part('rail', 'StepRail', {
    'labels': [for (final s in steps) s['label']],
    'details': [for (final s in steps) s['detail']],
    'index': at(path),
  });
}

void listen(MockAgent agent, void Function(String said) reply) {
  agent.onAction = (name, context) {
    if (name == 'reshape') reply('${context['text']}'.toLowerCase());
  };
}
