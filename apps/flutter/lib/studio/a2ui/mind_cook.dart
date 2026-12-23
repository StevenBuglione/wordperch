import 'agent.dart';
import 'mind_books.dart';
import 'mind_notes.dart';
import 'scenes.dart';

const _page = Scenes.page;

const _soup = <String, Object?>{
  'title': 'Green pea soup',
  'base': 2,
  'ingredients': [
    {'name': 'Butter', 'color': 'gold', 'shape': 'liquid', 'amount': .25},
    {'name': 'Onion', 'color': 'cream', 'shape': 'slice', 'amount': .6},
    {'name': 'Stock', 'color': 'gold', 'shape': 'liquid', 'amount': .7},
    {'name': 'Peas', 'color': 'green', 'shape': 'bead', 'amount': 1},
    {'name': 'Soup', 'color': 'green', 'shape': 'liquid', 'amount': 1},
    {'name': 'Mint', 'color': 'teal', 'shape': 'leaf', 'amount': .4},
  ],
  'steps': [
    {
      'name': 'Soften',
      'text': 'Melt {20} g of butter. Cook an onion gently until it’s soft.',
      'vessel': 'pot',
      'in': ['Butter', 'Onion'],
      'minutes': 6,
      'heat': .45,
    },
    {
      'name': 'Pour',
      'text': 'Pour in {500} ml of stock and bring it to the boil.',
      'vessel': 'pot',
      'in': ['Butter', 'Onion', 'Stock'],
      'minutes': 0,
      'heat': .8,
    },
    {
      'name': 'Simmer',
      'text': 'Add {300} g of peas and simmer until they’re tender.',
      'vessel': 'pot',
      'in': ['Butter', 'Onion', 'Stock', 'Peas'],
      'minutes': 8,
      'heat': 1,
    },
    {
      'name': 'Finish',
      'text': 'Blend most of it, then ladle it out. Scatter mint on top.',
      'vessel': 'bowl',
      'in': ['Soup', 'Peas', 'Mint'],
      'minutes': 0,
      'heat': .12,
    },
  ],
};

const _squash = <String, Object?>{
  'title': 'Squash and chickpea bowl',
  'base': 2,
  'ingredients': [
    {'name': 'Squash', 'color': 'orange', 'shape': 'slice', 'amount': 1},
    {'name': 'Red onion', 'color': 'purple', 'shape': 'slice', 'amount': .5},
    {'name': 'Chickpeas', 'color': 'gold', 'shape': 'bead', 'amount': 1},
    {'name': 'Rice', 'color': 'white', 'shape': 'grain', 'amount': 1},
    {'name': 'Spinach', 'color': 'green', 'shape': 'leaf', 'amount': .8},
  ],
  'steps': [
    {
      'name': 'Roast',
      'text':
          'Spread {400} g of squash and an onion on a tray. Roast until the edges brown.',
      'vessel': 'tray',
      'in': ['Squash', 'Red onion'],
      'minutes': 30,
      'heat': .8,
    },
    {
      'name': 'Crisp',
      'text':
          'Fry {240} g of cooked chickpeas in a hot pan until they crackle.',
      'vessel': 'pan',
      'in': ['Chickpeas'],
      'minutes': 8,
      'heat': 1,
    },
    {
      'name': 'Serve',
      'text': 'Pile it over rice with a handful of spinach.',
      'vessel': 'bowl',
      'in': ['Rice', 'Squash', 'Chickpeas', 'Spinach'],
      'minutes': 0,
      'heat': .1,
    },
  ],
};

Future<void> playCook(MockAgent agent) async {
  final book = otherBook ? _squash : _soup;
  hear(agent, (said) async {
    final four = said.contains('four');
    if (four || said.contains('two')) {
      agent.put(_page, '/serves', four ? 4 : 2);
    }
    agent.update(_page, [
      askBar([
        if (four) 'Back to two people' else 'Cook for four',
      ], 'Swap something, or ask how'),
    ]);
  });
  agent.open(
    _page,
    [
      fullPage(
        '${book['title']}',
        ['cook'],
        note: 'A simple version. Timers run fast here.',
        dock: ['ask'],
      ),
      part('cook', 'CookAlong', {
        for (final key in ['steps', 'ingredients', 'at', 'serves', 'base'])
          key: at('/$key'),
      }),
      askBar(['Cook for four'], 'Swap something, or ask how'),
    ],
    {...book, 'at': 0, 'serves': 2, 'said': ''},
  );
}
