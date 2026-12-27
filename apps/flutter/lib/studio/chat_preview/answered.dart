import '../../data/api.dart' show Json;
import '../../ui/a2ui/stage_catalog.dart';
import '../sample_helpers.dart';
import '../sample_novel.dart';

typedef AnsweredChat = ({String id, String question, List<Json> parts});

Json _text(String words) => {'type': 'text', 'text': words};

Json _passage(
  int n,
  int chapter,
  String quote, {
  String? before,
  String? after,
}) {
  final place = SampleNovel.near(chapter - 1, quote);
  final start = place['offset'] as int;
  return {
    'type': 'citation',
    'label': 'Chapter $chapter',
    'chapterTitle': SampleNovel().titles[chapter - 1],
    'chapter': chapter,
    'quote': quote,
    'before': ?before,
    'after': ?after,
    'href': place['href'],
    'start': start,
    'end': start + quote.length,
    'n': n,
  };
}

const _coming = {'chapterTitle', 'before', 'after'};

List<Json> asInstalled(List<Json> parts) => [
  for (final part in parts)
    if (part['origin'] != 'web')
      {
        for (final MapEntry(:key, :value) in part.entries)
          if (!_coming.contains(key)) key: value,
        ..._cut(part),
      },
];

Json _cut(Json part) {
  final quote = part['quote'];
  if (quote is! String || quote.length <= 110) return const {};
  final short = quote.substring(0, 107).trimRight();
  return {'quote': '$short…', 'end': (part['start'] as int) + short.length};
}

Json _unnumbered(Json part) => {...part}..remove('n');

final _lamp = _passage(
  1,
  1,
  'He pushed the brass catch on the lamp and turned the wick down until they could see the other shore.',
  before: '“Which am I?”',
  after: 'A narrow stripe of pale stone marked the bank just above the water.',
);
final _stone = _passage(
  2,
  1,
  'Each time a wave broke over it a little more of the white was lost.',
  before: 'Mara put a finger on the stripe of stone.',
  after: 'She began to count again, this time under her breath.',
);
final _sheets = _passage(
  3,
  2,
  'There were two sheets in the box. One was for the pilot and one was for the keeper, and neither had been signed.',
  before:
      'In the kitchen the kettle was still warm. Someone had sat in her chair.',
);
final _ink = _passage(
  4,
  3,
  'By morning the ink had dried, and it was the wrong colour.',
  before: 'Nobody spoke on the way back.',
);
final _ferry = _passage(
  5,
  4,
  'The tide had turned, and the boat knew it before they did.',
  after: 'He had known all along. He had only been waiting to be asked.',
);
final _door = _passage(
  6,
  5,
  'It was fixed to a door so neatly fitted into the landing that she had crossed it twice without seeing it.',
  before: 'The light caught on a brass ring.',
  after: 'Mara took the key from her pocket.',
);
final _bell = _passage(
  7,
  5,
  'Far off, in the direction of the missing bridge, a bell rang once.',
);
const _web = <String, dynamic>{
  'type': 'citation',
  'origin': 'web',
  'label': 'Tide mill',
  'url': 'https://www.example.org/tide-mills',
  'quote':
      'A tide mill is a water mill driven by the rise and fall of the tide.',
  'n': 8,
};

const recapWords =
    '**A map that’s wrong.** Mara goes down to the crossing with her mother’s iron key and the coast she has drawn from memory since she was a child. The river is wider than it should be, and the little bridge has gone. Jory keeps the ferry steps, and he isn’t surprised. [1][2]\n\n'
    '**Two sheets.** In the house on the far bank she learns that the box held two maps, one for the pilot and one for the keeper. Neither is signed. Jory won’t say which one is hers. [3]\n\n'
    '**The ink changes.** They copy the coast again overnight. By morning the ink is the wrong colour, and a road runs where the river was. Mara starts calling it *the other coast*. [4]\n\n'
    '**The last ferry.** The pilot turns out to have known about the second map for years. He takes them back across, and the tide turns early. [5]\n\n'
    'At your spot in chapter 5, Mara has found a door set into the landing, under the water line. Her key fits. She’s waiting for the water to reach the last mark before she turns it. [6][7]';

final answeredChats = <AnsweredChat>[
  (
    id: 'short',
    question: 'Why does Jory turn the lamp down?',
    parts: [
      _text(
        'So they can see the far bank. With the wick low, their own light stops getting in the way. [1]\n\n'
        'He’s looking for the pale stripe of stone above the water. It’s the only mark both maps agree on, and Mara notices it’s already disappearing. [1][2][3]',
      ),
      _lamp,
      _stone,
      _sheets,
    ],
  ),
  (
    id: 'recap',
    question: 'Give me a two-minute recap of what I’ve read so far.',
    parts: [
      _text(recapWords),
      _lamp,
      _stone,
      _sheets,
      _ink,
      _ferry,
      _door,
      _bell,
      {
        'type': 'followups',
        'items': ['Which map does Mara have?'],
      },
    ],
  ),
  (
    id: 'table',
    question: 'How do the two maps differ?',
    parts: [
      _text(
        'They show the same coast, drawn for different people.\n\n'
        '| | Pilot | Keeper |\n|---|---|---|\n'
        '| Shows | The channel | The landing |\n'
        '| Bridge | Missing | Drawn |\n'
        '| Corner | Blank | Compass rose |\n\n'
        'Three things make Mara think hers is the pilot’s:\n\n'
        '1. **The blank corner.** Her mother always drew a compass rose there. [2]\n'
        '2. **The missing bridge.** Only someone steering would leave it out. [3]\n'
        '3. **The ink.**\n   - Blue on the coast\n   - Black where the road appears [4]\n\n'
        'None of that is proof. The book hasn’t said which one she has.',
      ),
      _lamp,
      _stone,
      _sheets,
      _ink,
    ],
  ),
  (
    id: 'web',
    question: 'Is the mill in the book a real kind of mill?',
    parts: [
      _text(
        'Yes. It’s a tide mill, which fills a pond at high tide and lets the water out through the wheel. [8]\n\n'
        'In the book it has stopped, and Jory says why in one line:\n\n'
        '> The tide had turned, and the boat knew it before they did.\n\n'
        'So the mill and the ferry fail for the same reason. The water no longer keeps to the times on the map. [5][6]',
      ),
      _ferry,
      _door,
      _web,
    ],
  ),
  (
    id: 'card',
    question: 'How is everyone connected?',
    parts: [
      _text(
        'Everything runs through Mara, though she doesn’t know it yet. Her mother drew both maps, and Jory has been looking after one of them. [3]',
      ),
      {'type': 'card', 'kind': 'picture', 'data': _ties},
      _text(
        'The pilot is the odd one out. He knows Jory, and he talks about Mara’s mother as if she had only just left. [5]',
      ),
      _sheets,
      _ferry,
    ],
  ),
  (
    id: 'earlier',
    question: 'Didn’t we already talk about the lamp?',
    parts: [
      _text(
        'We did. You thought Mara was drawn into the whole thing by Jory, and that she was wrong. [8] '
        'The lamp comes back once more after that. [1]',
      ),
      {
        'type': 'citation',
        'origin': 'chat',
        'label': 'Who keeps the lamp at the crossing?',
        'quote': 'Mara is wrong about Jory, I think.',
        'thread': 'marks',
        'messageId': 'marks-1',
        'n': 8,
      },
      {
        ..._lamp,
        'quote': 'He pushed the brass catch on the lamp…',
        'end': (_lamp['start'] as int) + 37,
        'after':
            'and turned the wick down until they could see the other shore.',
      },
    ],
  ),
  (
    id: 'noted',
    question: 'How does anyone here know the time?',
    parts: [
      _text(
        'They watch the water. You noted that nobody looks at a watch, and that being late means being underwater. [9]',
      ),
      {
        'type': 'citation',
        'origin': 'note',
        'label': 'Tides as a clock',
        'quote': 'So being late here means being underwater.',
        'page': 'hours',
        'block': 'hours-2',
        'n': 9,
      },
    ],
  ),
  (
    id: 'link',
    question: 'Where can I read about real tide mills?',
    parts: [
      _text(
        'Start with [how a tide mill works](https://www.example.org/tide-mills), then look for one near you. Some still grind flour on open days.\n\n'
        'The full address is https://www.example.org/tide-mills/visits.',
      ),
    ],
  ),
  (
    id: 'old',
    question: 'What has Mara noticed so far?',
    parts: [
      _text(
        'What Mara has noticed\n'
        '• The river is wider than she drew it\n'
        '• The stripe of stone is washing away\n'
        '• One corner of the map is blank\n\n'
        'She counts everything twice, so a wrong number matters to her.',
      ),
      _unnumbered(_stone),
      _unnumbered(_lamp),
      {'type': 'card', 'kind': 'ask', 'data': <String, dynamic>{}},
      {
        'type': 'followups',
        'items': ['Why does she count?'],
      },
    ],
  ),
  (
    id: 'digits',
    question: 'Is Jory hiding something?',
    parts: [
      _text(
        'It looks that way. He knows whose maps they are and doesn’t say. [1][4] He also turns the lamp down before she can ask. [2]',
      ),
    ],
  ),
  (
    id: 'failed',
    question: 'Who signed the first map?',
    parts: [
      {
        'type': 'problem',
        'code': 'ai_failed',
        'message': 'ChatGPT stopped before it could answer.',
        'retryable': true,
      },
    ],
  ),
  (
    id: 'helper',
    question: 'Can my Sunday book come on Saturday?',
    parts: [_text('It can. It would look like this:'), suggestedSaturday],
  ),
  (
    id: 'marks',
    question: 'Show me every kind of formatting.',
    parts: [
      _text(
        '## Keeping time by the water\n\n'
        'A tide comes in about every "12 hours and 25 minutes" -- so the bell can\'t ring at the same hour twice. Mara calls this *slow time*.\n\n'
        '### What she counts\n\n'
        '- Waves, until the stone is gone\n- Steps, from the lamp to the landing\n  - Nine going down\n  - Eight coming back\n- The bell, once\n\n'
        '> She could almost hear her mother telling her to wait until the water reached the last mark.\n\n'
        'If the tide takes \\(t\\) hours and drops by \\(h\\), the rate is\n\n\\[ r = \\frac{h}{t^2} \\times 60 \\]\n\n'
        'Her note reads `mark 7, slack water`, and the longest word in the book is Unwiederbringlichkeitsgefühl.',
      ),
    ],
  ),
];

const _sunday = {
  'day': 'sunday',
  'time': '16:00',
  'choices.evening': '180',
  'choices.shelf': '',
  'choices.lines': '1',
};

final suggestedSaturday = <String, dynamic>{
  'type': 'card',
  'kind': 'helper-change',
  'data': {
    'helper': 'sample-helper-1',
    'example': 'sunday-pick',
    'name': 'Sunday pick',
    'icon': 'moon',
    'changes': [
      {'place': 'day', 'value': 'saturday'},
    ],
    'from': SampleHelpers.madeOf(_sunday),
    'to': SampleHelpers.madeOf({..._sunday, 'day': 'saturday'}),
    'now': [_everyWeek('Sunday')],
    'then': [_everyWeek('Saturday')],
    'plain':
        '“Sunday pick”. Now: Every Sunday at 4 pm it picks one short book. With the change: Every Saturday at 4 pm it picks one short book.',
  },
};

List<Json> _everyWeek(String day) => [
  {'text': 'Every '},
  {'text': day, 'changed': true},
  {'text': ' at 4 pm it picks one short book.'},
];

final _ties = <String, dynamic>{
  'surface': 'ties',
  'title': 'Who’s who, up to chapter 5',
  'plain':
      'Mara’s mother drew both maps. Jory kept one for her and hasn’t told Mara. The pilot knew them both.',
  'source': 'reading',
  'chapter': 5,
  'messages': [
    {
      'version': '1.0',
      'createSurface': {
        'surfaceId': 'ties',
        'catalogId': stageCatalogId,
        'components': [stageRoot('Ties')],
        'dataModel': {
          'nodes': [
            _node('mara', 'Mara', 'Draws the coast'),
            _node('jory', 'Jory', 'Keeps the ferry steps'),
            _node('mother', 'Her mother', 'Drew both maps'),
            _node('pilot', 'The pilot', 'Took the last ferry'),
          ],
          'links': [
            _link('mara', 'jory', 'Doesn’t trust him yet'),
            _link('mara', 'mother', 'Left her the key'),
            _link('mara', 'pilot', 'Met in chapter 4'),
            _link('jory', 'pilot', ''),
          ],
          'focus': 'mara',
          'shape': 'web',
          'blanks': <String>[],
          'lit': <String>[],
        },
      },
    },
  ],
};

Json _node(String id, String name, String detail) => {
  'id': id,
  'name': name,
  'detail': detail,
  'line': '',
};
Json _link(String from, String to, String label) => {
  'from': from,
  'to': to,
  'label': label,
  'kind': 'tie',
};
