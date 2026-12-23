import 'agent.dart';
import 'mind_cook.dart';
import 'mind_equation.dart';
import 'mind_notes.dart';
import 'mind_route.dart';
import 'scenes.dart';
import 'studio_scene.dart';

const _page = Scenes.page;

const toolGroup = SceneGroup('Books as tools', [
  StudioScene('cook', 'Cook along', 'A recipe that keeps time', playCook),
  StudioScene(
    'route',
    'A day from a guidebook',
    'Follow it stop by stop',
    playRoute,
    tint: 'sea',
  ),
  StudioScene(
    'equation',
    'Move the equation',
    'Drag a number and see what follows',
    playEquation,
    tint: 'sea',
  ),
  StudioScene(
    'code',
    'Run it one step at a time',
    'Watch code sort a hand of cards',
    _code,
    tint: 'sea',
  ),
  StudioScene(
    'path',
    'A path through your books',
    'Six weeks, from books you own',
    _path,
  ),
]);

Map<String, Object?> _hand(List<int> cards) {
  final order = [for (var i = 0; i < cards.length; i++) i];
  final frames = <Message>[];
  void add(int line, int held, int against, int done, String said) =>
      frames.add({
        'order': [...order],
        'line': line,
        'held': held,
        'against': against,
        'done': done,
        'said': said,
      });
  add(0, -1, -1, 1, 'One card on its own is already in order.');
  for (var i = 1; i < order.length; i++) {
    final id = order[i], card = cards[id];
    add(1, id, -1, i, 'Pick up the $card.');
    var j = i;
    while (j > 0 && cards[order[j - 1]] > card) {
      final other = order[j - 1];
      add(2, id, other, i, 'Is ${cards[other]} bigger than $card? Yes.');
      order[j] = other;
      order[j - 1] = id;
      add(3, id, other, i, 'So ${cards[other]} moves over.');
      j--;
    }
    add(
      4,
      -1,
      -1,
      i + 1,
      j == 0
          ? 'Nothing left to pass. The $card goes first.'
          : 'The $card fits here.',
    );
  }
  add(5, -1, -1, order.length, 'Every card is in place.');
  return {
    'values': [
      for (final n in cards) {'text': '$n', 'height': n},
    ],
    'frames': frames,
  };
}

Future<void> _code(MockAgent agent) async {
  hear(agent, (said) async {
    final hand = _hand(
      said.contains('worst')
          ? [9, 7, 6, 4, 3, 2]
          : said.contains('sorted')
          ? [2, 3, 4, 6, 7, 9]
          : [6, 3, 9, 2, 7, 4],
    );
    agent
      ..put(_page, '/values', hand['values'])
      ..put(_page, '/frames', hand['frames']);
  });
  agent.open(
    _page,
    [
      fullPage('Sorting a hand of cards', ['code'], dock: ['ask']),
      part('code', 'StepCode', {
        'lines': at('/lines'),
        'values': at('/values'),
        'frames': at('/frames'),
      }),
      askBar([
        'Try the worst case',
        'Already sorted?',
        'The first hand',
      ], 'Change the cards, or ask why'),
    ],
    {
      'said': '',
      ..._hand([6, 3, 9, 2, 7, 4]),
      'lines': [
        {'text': 'for i in range(1, len(cards)):', 'in': 0},
        {'text': 'card, j = cards[i], i', 'in': 1},
        {'text': 'while j > 0 and cards[j-1] > card:', 'in': 1},
        {'text': 'cards[j] = cards[j-1]; j -= 1', 'in': 2},
        {'text': 'cards[j] = card', 'in': 1},
        {'text': 'print(cards)', 'in': 0},
      ],
    },
  );
}

const _meditations = 'paint:Meditations|Marcus Aurelius|gold';
const _enchiridion = 'paint:The Handbook|Epictetus|sea';
const _letters = 'paint:Letters from a Stoic|Seneca|rust';

List<Message> _weeks(String pace) => [
  for (final (cover, title, read, minutes, why) in [
    (
      _enchiridion,
      'What’s up to you',
      'The first five sections',
      15,
      'The whole idea in a few pages. Start here.',
    ),
    (
      _meditations,
      'A hard morning',
      'Meditations, Book 2',
      15,
      'Marcus braces himself for difficult people.',
    ),
    (
      _letters,
      'Your time is yours',
      'Seneca, Letter 1',
      20,
      'He asks who’s been taking your hours.',
    ),
    (
      _meditations,
      'Getting out of bed',
      'Meditations, Book 5',
      20,
      'Even an emperor argues with the blankets.',
    ),
    (
      _enchiridion,
      'When things go wrong',
      'The rest of the Handbook',
      25,
      'Back to Epictetus, now that he makes sense.',
    ),
    (
      _meditations,
      'The long view',
      'Meditations, Book 12',
      25,
      'His last book, and the calmest.',
    ),
  ])
    {
      'cover': cover,
      'title': title,
      'read': pace == 'short'
          ? 'Half of $read'.replaceFirst('Half of The', 'Half of the')
          : read,
      'minutes': pace == 'short'
          ? 10
          : pace == 'long'
          ? minutes + 15
          : minutes,
      'why': pace == 'long' ? '$why Then write a line back.' : why,
    },
];

Future<void> _path(MockAgent agent) async {
  hear(agent, (said) async {
    final pace = said.contains('ten')
        ? 'short'
        : said.contains('harder')
        ? 'long'
        : '';
    agent
      ..put(_page, '/weeks', _weeks(pace))
      ..update(_page, [
        askBar([
          if (pace != 'short') 'I only have ten minutes',
          if (pace != 'long') 'Make it harder',
          if (pace.isNotEmpty) 'Back to the first plan',
        ], 'Change the path'),
      ]);
  });
  agent.open(
    _page,
    [
      fullPage(
        'Six weeks of Stoics',
        ['path'],
        note: 'From three books you already own',
        dock: ['ask'],
      ),
      part('path', 'BookPath', {'weeks': at('/weeks'), 'at': at('/at')}),
      askBar(['I only have ten minutes', 'Make it harder'], 'Change the path'),
    ],
    {'at': 0, 'said': '', 'weeks': _weeks('')},
  );
}
