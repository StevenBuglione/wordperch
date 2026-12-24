import '../data/api.dart';

class SampleWay {
  String layout = 'plain';
  final rules = <Json>[];
  Json? trial;

  static const _opposites = [('short', 'long'), ('skip', 'write down')];

  Json told(Json? page, String? title) {
    final canTry = page != null;
    return {
      'layout': layout,
      'rules': [for (final rule in rules) _rule(rule)],
      'page': ?page,
      'bookTitle': ?title,
      'trial': ?trial,
      if (canTry) 'canTry': true,
    };
  }

  Json _rule(Json rule) {
    final words = (rule['words'] as String).toLowerCase();
    final later = rules.skip(rules.indexOf(rule) + 1);
    final newer = later.where((other) {
      final said = (other['words'] as String).toLowerCase();
      return _opposites.any(
        (pair) =>
            words.contains(pair.$1) && said.contains(pair.$2) ||
            words.contains(pair.$2) && said.contains(pair.$1),
      );
    }).firstOrNull;
    return {
      ...rule,
      if (newer != null)
        'setAsideBy': {'rule': newer['id'], 'words': newer['words']},
    };
  }

  void put(Json input, String id, String? title) {
    final rule = {
      'id': id,
      'words': input['words'],
      'author': 'reader',
      if (input['book'] case final book?) ...{
        'book': book,
        'bookTitle': ?title,
      },
    };
    final at = rules.indexWhere((rule) => rule['id'] == id);
    at < 0 ? rules.add(rule) : rules[at] = rule;
    if (trial?['rule'] == id) trial = null;
  }

  void remove(String id) {
    rules.removeWhere((rule) => rule['id'] == id);
    if (trial?['rule'] == id) trial = null;
  }

  Json ask(Json input, List<Json> blocks) {
    final rule = input['rule'] as String?;
    trial = {
      'id': input['operationId'],
      'page': input['page'],
      'rule': ?rule,
      'layout': ?input['layout'],
      'changes': true,
      'blocks': [
        for (final block in blocks)
          if (rule == null)
            {
              ...block,
              'fields': {
                ...block['fields'] as Json,
                if (block['kind'] == 'paragraph')
                  'cue': 'What did you notice here?',
              },
            }
          else
            {...block, 'text': (block['text'] as String).split('. ').first},
      ],
    };
    return {'id': input['operationId'], 'status': 'done'};
  }

  List<Json>? keep() {
    final kept = trial;
    trial = null;
    if (kept?['layout'] case final String chosen) layout = chosen;
    return (kept?['blocks'] as List?)?.cast<Json>();
  }
}
