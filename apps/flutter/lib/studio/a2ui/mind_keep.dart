import 'agent.dart';
import 'mind_notes.dart';
import 'mind_poster.dart';
import 'scenes.dart';
import 'studio_scene.dart';

const _page = Scenes.page;

const keepGroup = SceneGroup('Keep', [
  StudioScene(
    'keepsake',
    'A keepsake for every book',
    'Shaped by the way you read it',
    _keepsake,
  ),
  StudioScene('share', 'Make a poster', 'One line, three ways', playPoster),
  StudioScene(
    'atlas',
    'A map of your thinking',
    'Ideas that meet across books',
    _atlas,
  ),
]);

Future<void> _keepsake(MockAgent agent) async => agent.open(
  _page,
  [
    fullPage('Your shelf', ['shelf']),
    part('shelf', 'KeepsakeShelf', {'items': at('/items'), 'at': at('/at')}),
  ],
  {
    'at': 0,
    'items': [
      {
        'title': 'Moby-Dick',
        'text':
            'A petal for each of 34 nights. A gold seed for every line you marked.',
        'petals': 34,
        'seeds': 41,
        'hue': 196,
        'hue2': 262,
        'curl': .35,
      },
      {
        'title': 'The Great Gatsby',
        'text':
            'Two long nights and a morning. Nine petals, and seeds everywhere.',
        'petals': 9,
        'seeds': 52,
        'hue': 42,
        'hue2': 128,
        'curl': .95,
      },
      {
        'title': 'The Time Machine',
        'text': 'You read it in five sittings and marked almost nothing.',
        'petals': 15,
        'seeds': 7,
        'hue': 286,
        'hue2': 336,
        'curl': .1,
      },
      {
        'title': 'Dracula, so far',
        'text': 'Still opening. You’re at Chapter 13, always after dark.',
        'petals': 13,
        'seeds': 18,
        'hue': 352,
        'hue2': 378,
        'curl': .7,
      },
    ],
  },
);

Message _note(
  String id,
  String book,
  String name,
  String text,
  num hue,
  double x,
  double y,
) => {
  'id': id,
  'book': book,
  'name': name,
  'text': text,
  'hue': hue,
  'x': x,
  'y': y,
};

Future<void> _atlas(MockAgent agent) async => agent.open(
  _page,
  [
    fullPage('Where your ideas meet', ['atlas']),
    part('atlas', 'IdeaAtlas', {
      'notes': at('/notes'),
      'links': at('/links'),
      'guesses': at('/guesses'),
      'answers': at('/answers'),
      'onAnswer': event('link', {'answers': at('/answers')}),
    }),
  ],
  {
    'answers': <String, Object?>{},
    'notes': [
      _note(
        'g1',
        'The Great Gatsby',
        'Living backwards',
        'He’s not in love with her. He’s in love with five years ago.',
        128,
        .22,
        .18,
      ),
      _note(
        'g2',
        'The Great Gatsby',
        'The green light',
        'It’s smaller every time he gets closer to it.',
        128,
        .4,
        .3,
      ),
      _note(
        'g3',
        'The Great Gatsby',
        'Big parties',
        'Nobody there knows the host.',
        128,
        .13,
        .35,
      ),
      _note(
        'd1',
        'Dracula',
        'Being invited in',
        'He needs you to say yes first.',
        350,
        .78,
        .25,
      ),
      _note(
        'd2',
        'Dracula',
        'Keeping secrets',
        'Everyone stays quiet to be kind, and it makes things worse.',
        350,
        .88,
        .43,
      ),
      _note(
        'd3',
        'Dracula',
        'Old and new',
        'Trains and typewriters against something ancient.',
        350,
        .65,
        .42,
      ),
      _note(
        'o1',
        'Dorian Gray',
        'The hidden picture',
        'The face stays perfect because something else is paying.',
        38,
        .2,
        .68,
      ),
      _note(
        'o2',
        'Dorian Gray',
        'Bad advice',
        'Lord Henry never does any of the things he recommends.',
        38,
        .37,
        .82,
      ),
      _note(
        's1',
        'Origin of Species',
        'Slow change',
        'Too slow to see, so nobody believed it.',
        205,
        .7,
        .72,
      ),
      _note(
        's2',
        'Origin of Species',
        'Fitting in',
        'It isn’t the strongest. It’s whoever suits the place.',
        205,
        .84,
        .86,
      ),
    ],
    'links': [
      {'from': 'g1', 'to': 'g2'},
      {'from': 'g1', 'to': 'g3'},
      {'from': 'd1', 'to': 'd2'},
      {'from': 'd1', 'to': 'd3'},
      {'from': 'o1', 'to': 'o2'},
      {'from': 's1', 'to': 's2'},
    ],
    'guesses': [
      {
        'from': 'g1',
        'to': 'o1',
        'why':
            'Gatsby and Dorian both try to stop time. One uses money, the other a painting.',
      },
      {
        'from': 'd1',
        'to': 'o2',
        'why': 'The Count and Lord Henry both need someone to let them in.',
      },
      {
        'from': 'd3',
        'to': 's1',
        'why': 'Both notes are about the very old living on inside the new.',
      },
    ],
  },
);
