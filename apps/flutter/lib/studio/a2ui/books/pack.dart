import 'dart:convert';

import '../agent.dart';
import '../scenes.dart';
import '../studio_scene.dart';
import 'pack_quiz.dart';

typedef Card = StudioScene? Function(BookPack book);

class BookPack {
  BookPack({
    required this.id,
    required this.title,
    required this.author,
    required this.cover,
    required this.place,
    required this.tint,
    required List<String> answers,
  }) : cards = {for (final a in answers) ...(jsonDecode(a) as Map).cast()};
  final String id, title, author, cover, tint;
  final int place;
  final Map<String, Object?> cards;

  Message map(String name) => switch (cards[name]) {
    final Map<Object?, Object?> m => m.cast(),
    _ => const {},
  };
  List<Message> rows(String name) => _rows(cards[name]);
  static List<Message> _rows(Object? value) => [
    if (value is List)
      for (final row in value)
        if (row is Map) row.cast(),
  ];
  List<Object?> words(Message from, String key) => [
    for (final row in rows2(from, 'lines')) row[key],
  ];
  List<Message> rows2(Message from, String key) => _rows(from[key]);

  late final scenes = [
    for (final card in _cards)
      if (card(this) case final scene?) scene,
  ];

  StudioScene scene(String name, String heading, String about, Play play) =>
      StudioScene('$id-$name', heading, about, play, tint: tint);

  Message page(List<String> children) =>
      part('root', 'Page', {'cover': cover, 'children': children});

  void full(MockAgent agent, String card, Message props, Message data) =>
      agent.open(Scenes.page, [part('root', card, props)], data);
}

const _cards = <Card>[
  _recap,
  _landscape,
  _lift,
  _mood,
  _cook,
  _model,
  _theory,
  _journey,
  packQuiz,
];

StudioScene? _recap(BookPack book) => book.rows('recap').isEmpty
    ? null
    : book.scene(
        'recap',
        'Previously on',
        'The story so far, in four pictures',
        (agent) async => book.full(
          agent,
          'Recap',
          {
            'pages': book.rows('recap'),
            'page': at('/page'),
            'closing': 'Keep reading',
            'onDone': event('open', {'scene': 'all'}),
          },
          {'page': 0},
        ),
      );

StudioScene? _landscape(BookPack book) {
  final land = book.map('landscape');
  if (land.isEmpty) return null;
  const colors = [0xffff6b5e, 0xff62c4ff, 0xfff2c14e];
  return book.scene(
    'landscape',
    'The book as a landscape',
    'Fly over it and follow a thread',
    (agent) async => book.full(
      agent,
      'Landscape',
      {
        'title': book.title,
        'chapters': land['chapters'],
        'lights': land['lights'],
        'threads': [
          for (final (i, t) in book.rows2(land, 'threads').indexed)
            {...t, 'color': colors[i % 3]},
        ],
        'place': book.place,
        'chapter': at('/chapter'),
        'thread': at('/thread'),
        'quiet': false,
        'onRead': event('open', {'scene': '${book.id}-lift'}),
      },
      {'chapter': 0, 'thread': ''},
    ),
  );
}

StudioScene? _lift(BookPack book) {
  final lift = book.map('lift');
  if (lift.isEmpty) return null;
  final focus = book.words(lift, 'focus');
  final scene = {
    ...(lift['scene']! as Map).cast<String, Object?>(),
    'beats': [
      for (final f in focus) {'focus': f ?? ''},
    ],
  };
  return book.scene(
    'lift',
    'Lift a passage',
    'The scene builds itself, line by line',
    (agent) async => book.full(
      agent,
      'LiftPage',
      {
        'heading': lift['heading'],
        'parts': [
          {
            'lift': true,
            'scene': scene,
            'sentences': book.words(lift, 'say'),
            'notes': book.words(lift, 'note'),
            'plain': book.words(lift, 'plain'),
            'closer': book.words(lift, 'closer'),
          },
        ],
        'hints': const <Message>[],
        'lifted': at('/lifted'),
        'line': at('/line'),
        'voice': at('/voice'),
        'quiet': false,
        'onLift': event('lift'),
      },
      {'lifted': false, 'line': 0, 'voice': 'What’s happening'},
    ),
  );
}

StudioScene? _mood(BookPack book) => book.rows('mood').isEmpty
    ? null
    : book.scene(
        'mood',
        'Atmosphere',
        'The page becomes the place',
        (agent) async => book.full(
          agent,
          'MoodPages',
          {'passages': book.rows('mood'), 'on': at('/on')},
          {'on': true},
        ),
      );

StudioScene? _cook(BookPack book) {
  final cook = book.map('cook');
  if (cook.isEmpty) return null;
  final serves = cook['serves'] ?? 4;
  return book.scene(
    'cook',
    'Cook along',
    '${cook['title']}, one step at a time',
    (agent) async => agent.open(
      Scenes.page,
      [
        part('root', 'FullPage', {
          'title': cook['title'],
          'note': 'Serves $serves. Timers run fast here.',
          'cover': book.cover,
          'children': ['cook'],
        }),
        part('cook', 'CookAlong', {
          'steps': cook['steps'],
          'ingredients': cook['ingredients'],
          'at': at('/at'),
          'serves': serves,
          'base': serves,
        }),
      ],
      {'at': 0},
    ),
  );
}

StudioScene? _model(BookPack book) {
  final model = book.map('model');
  if (model.isEmpty) return null;
  return book.scene(
    'model',
    'A working model',
    '${model['title']}',
    (agent) async => agent.open(
      Scenes.page,
      [
        book.page(['title', 'line', 'lab']),
        part('title', 'Heading', {'text': model['title']}),
        part('line', 'Prose', {'text': model['line']}),
        part('lab', 'ModelLab', {
          'model': model,
          'dials': at('/dials'),
          'guess': at('/guess'),
          'onFinish': event('ran', {'guess': at('/guess')}),
        }),
      ],
      {
        'dials': [for (final d in book.rows2(model, 'dials')) d['value'] ?? .5],
        'guess': .5,
      },
    ),
  );
}

StudioScene? _theory(BookPack book) {
  final theory = book.map('theory');
  if (theory.isEmpty) return null;
  return book.scene(
    'theory',
    'Your theory board',
    'Pin the clues, then find out',
    (agent) async => agent.open(
      Scenes.page,
      [
        book.page(['theory']),
        part('theory', 'TheoryBoard', {
          ...theory,
          'from': 'Your theory',
          'next': 'Find out',
          'pinned': at('/pinned'),
          'sure': at('/sure'),
          'settled': at('/settled'),
          'onSettle': event('settle', {'pinned': at('/pinned')}),
        }),
      ],
      {
        'pinned': [
          for (final c in book.rows2(theory, 'clues').take(1)) c['id'],
        ],
        'sure': .4,
        'settled': false,
      },
    ),
  );
}

StudioScene? _journey(BookPack book) => book.rows('journey').length < 3
    ? null
    : book.scene(
        'journey',
        'Where it happens',
        'The real places it names, on a map',
        (agent) async => agent.open(
          Scenes.page,
          [
            book.page(['book', 'map', 'scrub']),
            part('book', 'BookHeader', {
              'title': book.title,
              'detail': '${book.author}\nYou’re in Chapter ${book.place}',
              'cover': book.cover,
            }),
            part('map', 'Journey', {
              'title': 'Places in the book',
              'linked': false,
              'stops': book.rows('journey'),
              'chapter': at('/chapter'),
            }),
            part('scrub', 'ChapterScrubber', {
              'chapter': at('/chapter'),
              'total': book.place,
              'place': book.place,
              'names': [
                for (final c in book.rows2(book.map('landscape'), 'chapters'))
                  c['name'],
              ],
            }),
          ],
          {'chapter': book.place},
        ),
      );
