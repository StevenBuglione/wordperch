import '../data/api.dart';

class SampleNovel {
  SampleNovel({this.place}) : _chapters = _short, _nested = false;
  SampleNovel.long({this.place}) : _chapters = _hundred, _nested = true;
  final Json? place;
  final List<(String, int)> _chapters;
  final bool _nested;

  static const _short = <(String, int)>[
    ('The Crossing', 9),
    ('The House on the Far Bank', 13),
    ('Salt and Ink', 6),
    ('What the Pilot Knew', 10),
    ('A Door Under the Water', 15),
    ('Jory', 5),
    ('The Second Map', 11),
    ('Low Tide', 7),
    ('The Last Ferry', 12),
  ];
  static const _parts = ['The River', 'The House', 'The Sea', 'The Map'];
  static final _hundred = <(String, int)>[
    for (final (part, name) in _parts.indexed) ...[
      ('Part ${part + 1}: $name', 1),
      for (var i = part * 25 + 1; i <= part * 25 + 25; i++)
        ('$i. ${_short[i * 4 % _short.length].$1}', 2 + i % 3),
    ],
  ];
  static const _refs = 'abcdefghi';

  static const _paragraphs = [
    'The old iron key was still cold. Mara held it close as she walked down the path to the water. A single lamp moved between the windows of the house on the far bank.',
    'She had drawn the coastline from memory so many times that the curves felt like handwriting. Only the river had changed. It was wider now, and the little bridge had gone.',
    '“Who has the other map?” she asked. Jory looked up from the ferry steps. For a moment the only sound was the water moving under the boards.',
    'The rest of the paper had yellowed in the sun. In the corner where her mother always drew a compass rose there was a small square of clean white.',
    'He pushed the brass catch on the lamp and turned the wick down until they could see the other shore. A narrow stripe of pale stone marked the bank just above the water.',
    'The ferry had once come every hour. Children on their way to school would run the last part of the path to hear the bell. Now the rope lay in a heap at the foot of the steps.',
    'Mara put a finger on the stripe of stone. Each time a wave broke over it a little more of the white was lost. She began to count again, this time under her breath.',
    'A knock came from below. Then a second. Something was moving steadily against the current, in the cool space under the steps.',
    'The light caught on a brass ring. It was fixed to a door so neatly fitted into the landing that she had crossed it twice without seeing it.',
    'She could almost hear her mother telling her to wait until the water reached the last mark. Across the river, the light went out.',
    'A gull landed on the old post and shook its wings. When the next wave came, the stone did not reappear.',
    'Far off, in the direction of the missing bridge, a bell rang once. The map lifted at one corner, and a line of blue ink began to spread across the paper.',
    'Nobody spoke on the way back. The tide had turned, and the boat knew it before they did.',
    'In the kitchen the kettle was still warm. Someone had sat in her chair, and had been careful to put it back.',
    'There were two sheets in the box. One was for the pilot and one was for the keeper, and neither had been signed.',
  ];
  static const _closing = [
    'Mara held the lamp low. The path ended at her feet.',
    'She closed the door behind her, and the house let her go.',
    'By morning the ink had dried, and it was the wrong colour.',
    'He had known all along. He had only been waiting to be asked.',
    'The water rose to the last step, and then it stopped.',
    'Jory was already gone.',
    'The two maps did not match. They were never meant to.',
    'Where the river had been, there was a road.',
    'The bell rang once more, and this time she answered.',
  ];

  int? depth(String title) => !_nested || title.startsWith('Part ') ? null : 1;

  late final titles = [for (final (title, _) in _chapters) title];

  String text(String title) {
    final at = titles.indexOf(title);
    final (_, count) = _chapters[at];
    return [
      title,
      for (var i = 0; i < count; i++)
        _paragraphs[(at * 4 + i) % _paragraphs.length],
      _closing[at % _closing.length],
    ].join('\n\n');
  }

  List<Json> marks(String title) => [
    {'kind': 'heading', 'level': 1, 'start': 0, 'end': title.length},
  ];

  static Json near(int chapter, String words) {
    final novel = SampleNovel();
    final text = novel.text(novel.titles[chapter]);
    final at = text.lastIndexOf(words);
    return {
      'href': _refs[chapter],
      'offset': at < 0 ? 0 : at,
      'revision': 1,
      'editionId': 'sample-0',
    };
  }
}
