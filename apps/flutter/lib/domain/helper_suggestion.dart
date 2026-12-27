import '../data/api/models.g.dart';
import 'wire_values.dart';

typedef SaidWord = ({String text, bool changed});

enum SuggestionState { open, kept, moved, gone }

class HelperSuggestion {
  const HelperSuggestion._(
    this.helper,
    this.example,
    this.name,
    this.changes,
    this.from,
    this.to,
    this.now,
    this.then,
    this.plain,
  );

  static HelperSuggestion? read(Json card) {
    if (card case {
      'kind': 'helper-change',
      'data':
          {
            'helper': final String helper,
            'name': final String name,
            'changes': final List<dynamic> changes,
            'from': final String from,
            'to': final String to,
            'now': final List<dynamic> now,
            'then': final List<dynamic> then,
            'plain': final String plain,
          } &&
          final Map<dynamic, dynamic> data,
    }) {
      final turned = _whole(changes, _change);
      final before = _whole(now, _sentence), after = _whole(then, _sentence);
      if (turned == null || before == null || after == null) return null;
      return HelperSuggestion._(
        helper,
        data['example'] as String?,
        name,
        turned,
        from,
        to,
        before,
        after,
        plain,
      );
    }
    return null;
  }

  final String helper, name, from, to, plain;
  final String? example;
  final List<HelperChange> changes;
  final List<List<SaidWord>> now, then;

  SuggestionState stateOf(String? fingerprint) => switch (fingerprint) {
    null => SuggestionState.open,
    final it when it == to => SuggestionState.kept,
    final it when it == from => SuggestionState.open,
    _ => SuggestionState.moved,
  };

  HelperEdit get edit => HelperEdit(changes: changes, from: from, to: to);

  static List<T>? _whole<T extends Object>(
    List<dynamic> all,
    T? Function(dynamic) read,
  ) {
    final found = [for (final each in all) ?read(each)];
    return found.isEmpty || found.length != all.length ? null : found;
  }

  static HelperChange? _change(dynamic change) => switch (change) {
    {'place': final String place, 'value': final String value} => HelperChange(
      place: place,
      value: value,
    ),
    _ => null,
  };

  static List<SaidWord>? _sentence(dynamic sentence) =>
      sentence is List<dynamic> ? _whole(sentence, _word) : null;

  static SaidWord? _word(dynamic word) => switch (word) {
    {'text': final String text} && final Map<dynamic, dynamic> said => (
      text: text,
      changed: said['changed'] == true,
    ),
    _ => null,
  };
}
