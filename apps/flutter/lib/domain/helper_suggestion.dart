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

  static HelperSuggestion? read(Json card) => switch (card) {
    {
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
    } =>
      HelperSuggestion._(
        helper,
        data['example'] as String?,
        name,
        [
          for (final change in changes)
            if (change case {
              'place': final String place,
              'value': final String value,
            })
              HelperChange(place: place, value: value),
        ],
        from,
        to,
        _sentences(now),
        _sentences(then),
        plain,
      ),
    _ => null,
  };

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

  static List<List<SaidWord>> _sentences(List<dynamic> all) => [
    for (final sentence in all.whereType<List<dynamic>>())
      [
        for (final word in sentence)
          if (word
              case {'text': final String text} &&
                  final Map<dynamic, dynamic> said)
            (text: text, changed: said['changed'] == true),
      ],
  ];
}
