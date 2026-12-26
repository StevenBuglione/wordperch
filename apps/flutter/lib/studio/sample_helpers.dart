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
  };
  static const _days = {
    'sunday': 'Sunday',
    'friday': 'Friday',
    'saturday': 'Saturday',
  };
  static const _evenings = {
    '120': 'two hours',
    '180': 'three hours',
    '240': 'four hours',
  };
  static const quote =
      'She counted the lamps along the harbour until the sea ran out of dark.';

  String keep(String example) => _keep(example, const {}).id;

  void show(String id) => _kept[id]!.onTv = true;

  _Kept _keep(String example, Map<String, String> chosen) {
    final kept = _Kept('sample-helper-${++_made}', example, {
      'day': 'sunday',
      'time': '16:00',
      'choices.evening': '180',
      'choices.shelf': '',
      if (example == 'morning-line') 'time': '07:30',
      ...chosen,
    }, example == 'sunday-pick' ? 1 : 0);
    return _kept[kept.id] = kept;
  }

  Json get message => {
    'id': 'helper-$_told',
    'kind': 'helper',
    'at': 4,
    'title': 'Sunday pick',
    'body': 'Tonight: ${books[2]['title']}, about 2 h 24 min.',
    'helperId': _told,
    'unread': true,
  };

  Json? get home => {
    'offer': offered && !_closed.contains('offer') && _kept.isEmpty,
    'cards': [
      for (final one in _kept.values)
        if (one.on)
          {
            'id': one.id,
            'example': one.example,
            'name': _names[one.example],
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
        if (body['on'] case final bool on) one.on = on;
        if (body['onTv'] case final bool onTv) one.onTv = onTv;
        if (body['messages'] case final int most) one.messages = most;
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
      if (!place) 'length': 'about 2 h ${10 + i * 7 % 50} min',
      'day': ?day,
      if (place) 'progressPercent': 94 - i * 5,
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
        'empty': 'Your next book for a Sunday evening will be here.',
      'press': {'rule': 'pick', 'words': 'Pick another'},
    },
    'morning-line' => {
      'books': <Json>[],
      'quote': {'text': quote, 'book': _book(1)},
    },
    _ => {
      'books': [for (var i = 0; i < 4; i++) _book(i, place: true)],
    },
  };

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
      'books': [for (var i = 2; i < 5; i++) books[i % books.length]['id']],
    },
    {
      'value': 'collection-short',
      'words': 'Short and strange',
      'count': 3,
      'books': [for (var i = 5; i < 8; i++) books[i % books.length]['id']],
    },
  ];

  String _shelf(String value) =>
      _collections.where((one) => one['value'] == value).firstOrNull?['words']
          as String? ??
      'your books';

  List<Json> _sentences(_Kept one) => [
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
            options: _days,
          ),
          _says(' at '),
          _word(
            _clockWords(one.chosen['time']!),
            'time',
            'What time',
            one.chosen['time']!,
            'clock',
          ),
          _says(', pick a book from '),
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
          _says(' I haven’t started and can finish in '),
          _word(
            _evenings[one.chosen['choices.evening']]!,
            'choices.evening',
            'How long an evening is',
            one.chosen['choices.evening']!,
            'one',
            options: _evenings,
          ),
          _says('.'),
        ],
        'morning-line' => [
          _says('Every morning at '),
          _word(
            _clockWords(one.chosen['time']!),
            'time',
            'What time',
            one.chosen['time']!,
            'clock',
          ),
          _says(', show me one line I highlighted.'),
        ],
        _ => [_says('On Home, show the books I’m at least 75% through.')],
      },
    },
  ];

  static String _clockWords(String value) {
    final hour = int.parse(value.split(':').first);
    final shown = hour % 12 == 0 ? 12 : hour % 12;
    return '$shown:${value.split(':').last} ${hour < 12 ? 'AM' : 'PM'}';
  }

  Json _all() => {
    'helpers': [
      for (final one in _kept.values)
        {
          'id': one.id,
          'example': one.example,
          'name': _names[one.example],
          'icon': 'moon',
          'state': _state(one),
          'line': _waits(one)
              ? 'Which collection now?'
              : one.example == 'sunday-pick'
              ? 'Next one Sunday at 4:00 PM'
              : 'On your Home',
          'books': _pictured(one),
          if (one.example == 'morning-line') 'quote': quote,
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
    'sunday-pick' => [
      for (var i = 0; i < 3; i++)
        books[(one.picked + 1 + i) % books.length]['id'],
    ],
    'nearly-done' => [books.first['id']],
    _ => const [],
  };

  String _state(_Kept one) => _waits(one)
      ? 'waiting'
      : one.on
      ? 'on'
      : 'paused';

  static const _may = {
    'sunday-pick':
        'It can see your books and how far you are. It sends you one message a week at most.',
    'morning-line':
        'It can see the lines you highlighted. It sends no messages.',
    'nearly-done':
        'It can see your books and how far you are. It sends no messages.',
  };

  Json _preview(String example, Map<String, String> chosen) {
    final one = _Kept('', example, {
      'day': 'sunday',
      'time': example == 'morning-line' ? '07:30' : '16:00',
      'choices.evening': '180',
      'choices.shelf': '',
      ...chosen,
    }, 0);
    return {
      'example': example,
      'name': _names[example],
      'icon': 'moon',
      'sentences': _sentences(one),
      'also': <Json>[],
      'title': example == 'sunday-pick' ? 'Your first one' : 'On your Home',
      'card': example == 'sunday-pick'
          ? {
              'books': [for (var i = 2; i < 5; i++) _book(i)],
            }
          : _card(one),
      if (example == 'sunday-pick') ...{'fits': 7, 'fitsWords': '7 fit'},
      'may': _may[example],
      'fingerprint': 'sample',
    };
  }

  Json _page(_Kept one) => {
    'id': one.id,
    'example': one.example,
    'name': _names[one.example],
    'icon': 'moon',
    'state': _state(one),
    'onTv': one.onTv,
    if (one.example == 'sunday-pick') 'messages': one.messages,
    'sentences': _sentences(one),
    'also': <Json>[],
    'card': _card(one),
    'before': one.example == 'sunday-pick' ? 'Sundays before' : 'Before',
    if (one.example == 'sunday-pick') 'next': 'Sunday at 4:00 PM',
    'may': _may[one.example],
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
    ],
    'versions': [
      for (final (i, chosen) in [one.chosen, ...one.versions.reversed].indexed)
        {
          'version': one.versions.length + 1 - i,
          'when': i == 0 ? 'Today, 9:41 AM' : 'Yesterday, 8:02 PM',
          'sentence':
              (_sentences(_Kept('', one.example, chosen, 0)).first['words']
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
}
