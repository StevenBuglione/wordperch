import '../data/api.dart';

class SampleHelpers {
  SampleHelpers(this.books, {this.offered = false, bool helped = false}) {
    if (helped) _told = keep('sunday-pick');
  }
  final List<Json> books;
  bool offered;
  bool on = true;
  bool loses = false;
  final zones = <String>[];
  final _kept = <String, _Kept>{};
  final _closed = <String>{};
  int _made = 0;
  String? _told;

  static const _names = {
    'sunday-pick': 'Sunday pick',
    'morning-line': 'A line for the morning',
    'nearly-done': 'Nearly done',
    'reading-order': 'Read in order',
    'writers-i-like': 'More by writers I like',
    'keep-finished': 'Keep what I finish',
    'reading-diary': 'Reading diary',
  };
  static Iterable<String> get all => _names.keys;

  static const _days = {
    'every-day': 'day',
    'friday': 'Friday',
    'saturday': 'Saturday',
    'sunday': 'Sunday',
  };
  static final _dayChoices = {..._days, 'every-day': 'Every day'};
  static const _evenings = {
    '120': '2 hours',
    '180': '3 hours',
    '300': '5 hours',
  };
  static const _counts = {'1': 'one', '2': 'two', '3': 'three'};
  static const _seen = {'6': 'six', '8': 'eight', '12': 'twelve'};
  static const _lines = {
    '0': 'no lines from it',
    '1': 'the last line you highlighted',
    '3': 'the last three lines you highlighted',
  };
  static const quote =
      'She counted the lamps along the harbour until the sea ran out of dark.';

  String keep(String example) => _keep(example, const {}).id;

  void deletePage(String id) => _kept[id]!.torn = true;

  void show(String id) => _kept[id]!.onTv = true;

  _Kept _keep(String example, Map<String, String> chosen) {
    final kept = _Kept('sample-helper-${++_made}', example, {
      'day': 'sunday',
      'time': '16:00',
      'choices.evening': '180',
      'choices.shelf': '',
      'choices.lines': '1',
      if (example == 'morning-line') 'time': '07:30',
      if (example case 'reading-order' || 'keep-finished')
        'choices.shelf': 'collection-rainy',
      ...chosen,
    }, example == 'sunday-pick' ? 1 : 0);
    return _kept[kept.id] = kept;
  }

  String? _named(_Kept one) => switch (one.example) {
    'sunday-pick' when one.chosen['day'] == 'every-day' => 'Daily pick',
    'sunday-pick' => '${_days[one.chosen['day']]} pick',
    'morning-line' => switch (int.parse(one.chosen['time']!.split(':').first)) {
      < 12 => 'A line for the morning',
      < 18 => 'A line for the day',
      _ => 'A line for the evening',
    },
    _ => _names[one.example],
  };

  Json get message => {
    'id': 'helper-$_told',
    'kind': 'helper',
    'at': 4,
    'title': 'Sunday pick',
    'body': 'Today: ${books[2]['title']}, about 2 hours.',
    'helperId': _told,
    'unread': true,
  };

  Json? get home => {
    'offer': offered && !_closed.contains('offer') && _kept.isEmpty,
    'cards': [
      for (final one in _kept.values)
        if (one.on && one.example != 'reading-diary')
          {
            'id': one.id,
            'example': one.example,
            'name': _named(one),
            'icon': 'moon',
            'card': _card(one),
          },
    ],
  };

  Json tv() => {
    'offer': false,
    'cards': [
      for (final card in home!['cards'] as List)
        if (_kept[(card as Json)['id']]!.onTv) card,
    ],
  };

  Json? get admin => {
    'on': on,
    'helpers': _kept.length,
    'readersWithHelpers': _kept.isEmpty ? 0 : 1,
    'runs': _kept.length * 7,
    'tookMs': _kept.length * 640,
    'readers': [
      {'id': 'u', 'name': 'Alex Reader', 'on': true},
      {'id': 'v', 'name': 'Mae', 'on': false},
    ],
  };

  Object? reply(String method, String path, Json body) {
    if (path == 'admin/helpers') {
      if (method == 'PUT' && body['reader'] == null) on = body['on'] == true;
      return admin;
    }
    if (!path.startsWith('me/helpers')) return null;
    final parts = path.split('/').skip(2).toList();
    return switch ((method, parts)) {
      ('GET', []) => _all(),
      ('POST', []) => _page(_keep(body['example'] as String, _chosen(body))),
      ('PUT', ['clock']) => _clock(body),
      ('POST', ['preview']) => _preview(
        body['example'] as String,
        _chosen(body),
      ),
      (_, ['offer']) => _done(() => _closed.add('offer')),
      (_, [final id, ...final rest]) => switch (_kept[id]) {
        null => null,
        final one => _one(method, one, rest, body),
      },
      _ => null,
    };
  }

  Object _done(void Function() change) {
    change();
    return true;
  }

  Object _clock(Json body) => _done(() => zones.add(body['zone'] as String));

  static Map<String, String> _chosen(Json body) => {
    for (final change in body['changes'] as List? ?? const [])
      (change as Json)['place'] as String: change['value'] as String,
  };

  Object? _one(String method, _Kept one, List<String> rest, Json body) {
    switch ((method, rest)) {
      case ('GET', []):
        return _page(one);
      case ('GET', ['history']):
        return _history(one);
      case ('DELETE', []):
        return _done(() => _kept.remove(one.id));
      case (_, []):
        if (body['on'] case final bool on) {
          one.on = on;
          if (on) one.torn = false;
        }
        if (body['onTv'] case final bool onTv) one.onTv = onTv;
        if (body['messages'] case final int most) one.messages = most;
        if (body['to'] case final String to when to == madeOf(one.chosen)) {
          return _page(one);
        }
        if (_chosen(body) case final chosen when chosen.isNotEmpty) {
          one
            ..versions.add({...one.chosen})
            ..chosen.addAll(chosen);
        }
        if (body['backTo'] case final int version) {
          final back = one.versions[version - 1];
          one
            ..versions.add({...one.chosen})
            ..chosen = {...back};
        }
        return _page(one);
      case ('POST', ['press']):
        if (one.picked < books.length - 2) one.picked++;
        return _page(one);
      case ('POST', ['runs', final run, 'undo']):
        final at = int.parse(run.split('-').last);
        if (!one.undone.contains(at)) one.undone.add(at);
        return _page(one);
      default:
        return null;
    }
  }

  Json _book(int i, {String? day, bool place = false}) {
    final book = books[i % books.length];
    return {
      'id': book['id'],
      'title': book['title'],
      'author': book['author'],
      if (!place)
        'length': i.isEven ? 'About 2 hours' : 'About 2 and a half hours',
      'day': ?day,
      if (place) ...{
        'progressPercent': 94 - i * 5,
        'wordsLeft': 6000 + i * 5000,
      },
    };
  }

  static const _when = ['This Sunday', '20 December', '13 December'];

  Json _card(_Kept one) => switch (one.example) {
    'sunday-pick' => {
      'books': [
        for (var i = one.picked; i > 0; i--)
          if (!one.undone.contains(i))
            _book(i + 1, day: _when[(one.picked - i).clamp(0, 2)]),
      ],
      if (one.picked == one.undone.length)
        'empty': 'Your next book will be here.',
      'press': {'rule': 'pick', 'words': 'Pick another'},
    },
    'morning-line' => {
      'books': <Json>[],
      'quote': {'text': quote, 'book': _book(1)},
    },
    'reading-diary' => {'books': <Json>[], 'diary': _diary(one)},
    'reading-order' || 'keep-finished' => {
      'books': [
        if (!_asks(one))
          for (var i = 2; i < 7; i++) _book(i),
      ],
    },
    'writers-i-like' => {
      'books': [
        for (var i = 5; i < 8; i++)
          _book(i, day: one.id.isEmpty ? null : _when[i - 5]),
      ],
    },
    _ => {
      'books': [for (var i = 0; i < 4; i++) _book(i, place: true)],
    },
  };

  static const _days26 = [
    '26 December 2026',
    '14 December 2026',
    '2 December 2026',
  ];

  Json _diary(_Kept one) {
    final many = int.parse(one.chosen['choices.lines'] ?? '1');
    return {
      if (one.id.isNotEmpty && !one.torn) 'page': 'sample-diary',
      'title': 'Reading diary',
      'entries': [
        for (var i = one.id.isEmpty ? 0 : one.undone.length; i < 3; i++)
          {
            'book': _book(i + 2, day: _days26[i]),
            'lines': [
              if (i != 1)
                for (final line in [
                  quote,
                  'Nobody had asked the river.',
                  'It was enough to begin with.',
                ].take(many))
                  line,
            ],
          },
      ].take(one.id.isEmpty ? 3 : 1).toList(),
    };
  }

  static String madeOf(Map<String, String> chosen) => [
    for (final place in chosen.keys.toList()..sort()) '$place=${chosen[place]}',
  ].join('|');

  bool _waits(_Kept one) => loses && one.example == 'sunday-pick';

  Json _word(
    String words,
    String place,
    String title,
    String now,
    String kind, {
    Map<String, String> options = const {},
    bool optional = false,
    bool lost = false,
    List<Json>? collections,
  }) => {
    'text': words,
    'turn': {
      'place': place,
      'title': title,
      'now': now,
      'kind': kind,
      if (optional) 'optional': true,
      if (lost) 'lost': true,
      'options':
          collections ??
          [
            for (final MapEntry(:key, :value) in options.entries)
              {'value': key, 'words': value},
          ],
    },
  };

  Json _says(String words) => {'text': words};

  List<Json> get _collections => [
    {
      'value': 'collection-rainy',
      'words': 'Rainy days',
      'count': 6,
      'books': [for (var i = 2; i < 5; i++) _book(i)],
    },
    {
      'value': 'collection-short',
      'words': 'Short and strange',
      'count': 3,
      'books': [for (var i = 5; i < 8; i++) _book(i)],
    },
  ];

  String _shelf(String value) =>
      _collections.where((one) => one['value'] == value).firstOrNull?['words']
          as String? ??
      'your books';

  Json _count(_Kept one, String place, Map<String, String> options) => _word(
    options[one.chosen[place]] ?? options.values.first,
    place,
    place == 'one' ? 'How many it picks' : 'How many you see',
    one.chosen[place] ?? options.keys.first,
    'one',
    options: options,
  );

  List<Json> _also(_Kept one) => [
    if (one.example != 'reading-diary')
      {
        'words': switch (one.example) {
          'sunday-pick' => [
            _says('On Home, you see the last '),
            _count(one, 'latest', _seen),
            _says('.'),
          ],
          'morning-line' => [_says('On Home, you see the latest one.')],
          'writers-i-like' => [
            _says('On Home, you see the last '),
            _count(one, 'latest', _seen),
            _says('.'),
          ],
          'reading-order' => [
            _says('On Home, you see up to '),
            _count(one, 'latest', const {'12': 'twelve', '6': 'six'}),
            _says(' books from '),
            _orderShelf(one),
            _says(' you haven’t finished.'),
          ],
          'keep-finished' => [
            _says('On Home, you see up to '),
            _count(one, 'latest', const {'12': 'twelve', '6': 'six'}),
            _says(' books from '),
            _orderShelf(one),
            _says('.'),
          ],
          _ => [
            _says('On Home, you see up to '),
            _count(one, 'latest', _seen),
            _says(' books you’re reading, at least '),
            _word(
              '75',
              'percent',
              'How far',
              '75',
              'one',
              options: {
                for (final far in ['50', '75', '90']) far: far,
              },
            ),
            _says('% through.'),
          ],
        },
      },
  ];

  List<Json> _noticed(_Kept one) => switch (one.example) {
    'writers-i-like' => [
      _says(
        'When a book is added by the same author as one you’ve finished, it sends you a message.',
      ),
    ],
    'reading-diary' => [
      _says('When you finish a book, it goes into your reading diary with '),
      _word(
        _lines[one.chosen['choices.lines']]!,
        'choices.lines',
        'What goes with each book',
        one.chosen['choices.lines']!,
        'one',
        options: _lines,
      ),
      _says('.'),
    ],
    'keep-finished' => [
      _says('When you finish a book, it goes into '),
      _orderShelf(one),
      _says('.'),
    ],
    _ => [
      _says('When you finish a book from '),
      _orderShelf(one),
      _says(', it picks '),
      _count(one, 'next', const {'1': 'the next one', '2': 'the next two'}),
      _says(' you haven’t started and sends you a message.'),
    ],
  };

  static bool _collects(String example) =>
      example == 'reading-order' || example == 'keep-finished';

  bool _asks(_Kept one) =>
      _collects(one.example) && one.chosen['choices.shelf']!.isEmpty;

  Json _orderShelf(_Kept one) => _word(
    _asks(one) ? 'Which collection?' : _shelf(one.chosen['choices.shelf']!),
    'choices.shelf',
    'Which collection',
    one.chosen['choices.shelf']!,
    'collection',
    lost: _asks(one),
    collections: _collections,
  );

  List<Json> _sentences(_Kept one) => [
    if (one.example
        case 'reading-order' ||
            'writers-i-like' ||
            'keep-finished' ||
            'reading-diary')
      {'words': _noticed(one)}
    else if (one.example != 'nearly-done')
      {
        'words': switch (one.example) {
          'sunday-pick' => [
            _says('Every '),
            _word(
              _days[one.chosen['day']]!,
              'day',
              'Which day',
              one.chosen['day']!,
              'one',
              options: _dayChoices,
            ),
            _says(' at '),
            _word(
              _clockWords(one.chosen['time']!),
              'time',
              'What time',
              one.chosen['time']!,
              'clock',
            ),
            _says(' it picks '),
            _count(one, 'one', _counts),
            _says(
              one.chosen['choices.shelf']!.isEmpty
                  ? ' of '
                  : ' of the books in ',
            ),
            _waits(one)
                ? _word(
                    'which collection now?',
                    'choices.shelf',
                    'Which collection',
                    '',
                    'collection',
                    optional: true,
                    lost: true,
                    collections: _collections,
                  )
                : _word(
                    _shelf(one.chosen['choices.shelf']!),
                    'choices.shelf',
                    'Which collection',
                    one.chosen['choices.shelf']!,
                    'collection',
                    optional: true,
                    collections: _collections,
                  ),
            _says(' you haven’t started, at most '),
            _word(
              _evenings[one.chosen['choices.evening']]!,
              'choices.evening',
              'How long an evening is',
              one.chosen['choices.evening']!,
              'one',
              options: _evenings,
            ),
            _says(' long, never the same one twice, and sends you a message.'),
          ],
          'morning-line' => [
            _says('Every '),
            _word(
              _days['every-day']!,
              'day',
              'Which day',
              'every-day',
              'one',
              options: _dayChoices,
            ),
            _says(' at '),
            _word(
              _clockWords(one.chosen['time']!),
              'time',
              'What time',
              one.chosen['time']!,
              'clock',
            ),
            _says(' it picks '),
            _count(one, 'one', _counts),
            _says(' of your highlights, never the same one twice.'),
          ],
          _ => const <Json>[],
        },
      },
  ];

  static String _clockWords(String value) {
    final hour = int.parse(value.split(':').first);
    final shown = hour % 12 == 0 ? 12 : hour % 12;
    final minutes = value.split(':').last;
    final part = hour < 12 ? 'am' : 'pm';
    return '$shown${minutes == '00' ? '' : ':$minutes'} $part';
  }

  Json _all() => {
    'helpers': [
      for (final one in _kept.values)
        {
          'id': one.id,
          'example': one.example,
          'name': _named(one),
          'icon': 'moon',
          'state': _state(one),
          'line': _waits(one)
              ? 'Which collection now?'
              : one.example == 'sunday-pick'
              ? 'Next one Sunday at 4 pm'
              : switch (one.example) {
                  'reading-order' ||
                  'reading-diary' ||
                  'keep-finished' => 'When you finish a book',
                  'writers-i-like' => 'This Sunday',
                  _ => 'On your Home',
                },
          'books': _pictured(one),
          if (one.example case 'morning-line' || 'reading-diary')
            'quote': quote,
        },
    ],
    'examples': [
      for (final MapEntry(:key, :value) in _names.entries)
        {
          'id': key,
          'name': value,
          'icon': 'moon',
          'books': _pictured(_Kept('', key, const {}, 1)),
          if (key == 'morning-line') 'quote': quote,
        },
    ],
  };

  List<Object?> _pictured(_Kept one) => switch (one.example) {
    'sunday-pick' => [for (var i = 0; i < 3; i++) _book(one.picked + 1 + i)],
    'nearly-done' => [_book(0, place: true)],
    'reading-diary' => [if (one.id.isNotEmpty) _book(2)],
    'reading-order' || 'keep-finished' => [
      if (one.id.isNotEmpty)
        for (var i = 2; i < 5; i++) _book(i),
    ],
    'writers-i-like' => [
      if (one.id.isNotEmpty)
        for (var i = 5; i < 8; i++) _book(i),
    ],
    _ => const [],
  };

  String _state(_Kept one) => _waits(one)
      ? 'waiting'
      : one.on && !one.torn
      ? 'on'
      : 'paused';

  static const _seesBooks =
      'It can see your books and how far you are in them. It can’t change anything, and it doesn’t ask an AI.';

  static String _may(String example) => switch (example) {
    'morning-line' =>
      'It can see your highlights and notes. It can’t change anything, and it doesn’t ask an AI.',
    'keep-finished' =>
      'It can see your books and how far you are in them. It can put books in the collection you choose, and you can take that back. It doesn’t ask an AI.',
    'reading-diary' =>
      'It can see your books, how far you are in them and your highlights. It adds to one page in your notes, its own. It never changes or removes anything you wrote.',
    _ => _seesBooks,
  };

  Json _preview(String example, Map<String, String> chosen) {
    final one = _Kept('', example, {
      'day': 'sunday',
      'time': example == 'morning-line' ? '07:30' : '16:00',
      'choices.evening': '180',
      'choices.shelf': '',
      'choices.lines': '1',
      ...chosen,
    }, 0);
    return {
      'example': example,
      'name': _named(one),
      'icon': 'moon',
      'sentences': _sentences(one),
      'also': _also(one),
      'title': switch (example) {
        'sunday-pick' => 'Your first Sunday',
        'morning-line' => 'Your first morning',
        'writers-i-like' => 'It would have found',
        'reading-diary' => 'Your last few books would look like this',
        _ => 'Right now',
      },
      'card': example == 'sunday-pick'
          ? {
              'books': [for (var i = 2; i < 5; i++) _book(i)],
            }
          : _card(one),
      if (example == 'sunday-pick') ...{
        'fits': 7,
        'fitsWords': 'one of 7 that fit',
      },
      'may': _may(example),
      'fingerprint': 'sample',
    };
  }

  Json _page(_Kept one) => {
    'id': one.id,
    'example': one.example,
    'name': _named(one),
    'icon': 'moon',
    'state': _state(one),
    'onTv': one.onTv,
    if (one.example case 'sunday-pick' || 'reading-order' || 'writers-i-like')
      'messages': one.messages,
    'sentences': _sentences(one),
    'also': _also(one),
    'card': _card(one),
    'before': switch (one.example) {
      'sunday-pick' => 'Sundays before',
      'nearly-done' => 'Also',
      'reading-order' => 'After that',
      _ => 'Before',
    },
    if (one.example == 'sunday-pick')
      'next': '${_days[one.chosen['day']]} at 4 pm',
    if (one.torn)
      'stopped':
          'Its page isn’t in your notes any more, so it paused. Turn it on again and it starts a new page.',
    'may': _may(one.example),
    'fingerprint': madeOf(one.chosen),
  };

  Json _history(_Kept one) => {
    'runs': [
      if (one.example == 'sunday-pick')
        for (var i = one.picked; i > 0; i--)
          {
            'id': 'run-$i',
            'when': _when[(one.picked - i).clamp(0, 2)],
            'pressed': i > 1,
            'ended': 'done',
            'books': [_book(i + 1)],
            'told': i == 1,
            'undo': one.undone.contains(i) ? 'done' : 'possible',
          },
      if (one.example case 'keep-finished' || 'reading-diary')
        {
          'id': 'run-1',
          'when': _when.first,
          'pressed': false,
          'ended': 'done',
          'books': [_book(2)],
          'told': false,
          'undo': one.undone.contains(1) ? 'done' : 'possible',
        },
    ],
    'versions': [
      for (final (i, chosen) in [one.chosen, ...one.versions.reversed].indexed)
        {
          'version': one.versions.length + 1 - i,
          'when': i == 0 ? 'Today, 9:41 AM' : 'Yesterday, 8:02 PM',
          'sentence':
              ([
                        ..._sentences(_Kept('', one.example, chosen, 0)),
                        ..._also(one),
                      ].first['words']
                      as List)
                  .map((word) => (word as Json)['text'])
                  .join(),
          'now': i == 0,
        },
    ],
  };
}

class _Kept {
  _Kept(this.id, this.example, this.chosen, this.picked);
  final String id, example;
  Map<String, String> chosen;
  final versions = <Map<String, String>>[];
  final undone = <int>{};
  int picked;
  int messages = 1;
  bool on = true;
  bool onTv = false;
  bool torn = false;
}
