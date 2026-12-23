import 'agent.dart';
import 'mind_books.dart';
import 'mind_notes.dart';
import 'scenes.dart';

const _page = Scenes.page;

const _relativity = <String, Object?>{
  'title': 'Moving clocks run slow',
  'formula': 'ship / sqrt(1 - v^2)',
  'terms': [
    {
      'id': 'v',
      'name': 'Speed of the ship',
      'min': 0,
      'max': .99,
      'value': 0,
      'shown': 100,
      'unit': '% of light speed',
      'color': 'gold',
    },
    {
      'id': 'ship',
      'symbol': 't',
      'name': 'Time on the ship',
      'min': 1,
      'max': 20,
      'value': 10,
      'step': 1,
      'unit': ' years',
      'color': 'green',
    },
  ],
  'result': [
    {'symbol': 'T', 'name': 'Time at home', 'unit': ' years', 'digits': 1},
  ],
  'pictures': [
    {'thing': 'clock', 'of': 'ship', 'name': 'Ship'},
    {'thing': 'clock', 'of': 'result', 'name': 'Home'},
  ],
  'says': [
    {'text': 'Fly for {ship} at {v}. {result} pass at home.'},
  ],
  'source': 'From Einstein’s Relativity, in our words',
  'play': {'id': 'v', 'to': .8},
};

const _savings = <String, Object?>{
  'title': 'What a coin becomes',
  'formula': 'money * (1 + rate)^years',
  'terms': [
    {
      'id': 'years',
      'symbol': 'n',
      'name': 'How long you leave it',
      'min': 0,
      'max': 60,
      'value': 1,
      'step': 1,
      'unit': ' years',
      'color': 'teal',
    },
    {
      'id': 'rate',
      'symbol': 'r',
      'name': 'Interest each year',
      'min': 0,
      'max': .12,
      'value': .05,
      'shown': 100,
      'digits': 1,
      'unit': '%',
      'color': 'rose',
    },
    {
      'id': 'money',
      'symbol': 'm',
      'name': 'What you put in',
      'min': 10,
      'max': 500,
      'value': 100,
      'step': 10,
      'before': '£',
      'color': 'gold',
    },
  ],
  'result': [
    {'symbol': 'M', 'name': 'What you get back', 'before': '£'},
  ],
  'pictures': [
    {'thing': 'coin', 'of': 'money', 'name': 'You put in'},
    {'thing': 'coin', 'of': 'result', 'name': 'It becomes'},
  ],
  'says': [
    {'from': 0, 'text': 'After {years}, {money} has become {result}.'},
    {
      'from': 1000,
      'text':
          'You added nothing after the first day, and {money} still became {result}.',
    },
  ],
  'source': 'An idea Benjamin Franklin liked. The numbers are examples',
  'play': {'id': 'years', 'to': 30},
};

Future<void> playEquation(MockAgent agent) async {
  final book = otherBook ? _savings : _relativity;
  agent.open(
    _page,
    [
      fullPage('${book['title']}', ['sum']),
      part('sum', 'EquationCard', {
        for (final key in [
          'formula',
          'terms',
          'result',
          'pictures',
          'says',
          'source',
          'values',
        ])
          key: at('/$key'),
      }),
    ],
    {...book, 'values': <String, Object?>{}},
  );
  final play = book['play']! as Map<String, Object?>;
  if (!await agent.wait(1200)) return;
  for (var i = 1; i <= 26; i++) {
    agent.put(_page, '/values', {
      '${play['id']}': (play['to']! as num) * i / 26,
    });
    if (!await agent.wait(45)) return;
  }
}
