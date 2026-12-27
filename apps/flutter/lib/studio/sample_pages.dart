import '../data/api.dart';
import '../ui/a2ui/stage_catalog.dart';
import 'sample_way.dart';

typedef PagesReply = ({Object body, int status});

class SamplePages {
  SamplePages(this.empty, this.sources) {
    latest = this;
    if (!empty) _fill();
  }
  static SamplePages? latest;
  final bool empty;
  final List<Json> Function(String book) sources;

  static final start = DateTime.now().millisecondsSinceEpoch;
  static const _hour = 3600000;
  final _pages = <String, Json>{};
  final _blocks = <String, List<Json>>{};
  final _gone = <String, (Json, List<Json>)>{};
  final _before = <String, (Json, List<Json>)>{};
  final _unpaired = <String>{};
  int _turn = 0;
  final _way = SampleWay();

  static Json _block(
    String kind,
    String text, {
    Json fields = const {},
    int depth = 0,
    bool agent = false,
    List<Json> spans = const [],
    List<Json> from = const [],
  }) => {
    'kind': kind,
    'text': text,
    'depth': depth,
    'fields': fields,
    'spans': spans,
    'sources': from,
    'author': agent ? 'agent' : 'reader',
    'revision': 1,
  };

  static Json _line(String book, int chapter, String text) => _block(
    'passage',
    text,
    fields: {'chapter': chapter},
    from: [
      {
        'kind': 'passage',
        'book': book,
        'href': 'a',
        'start': 14,
        'end': 14 + text.length,
        'chapter': chapter,
      },
    ],
  );

  static Json _part(
    String part,
    String text,
    int chapter, [
    Json fields = const {},
  ]) => {
    ..._line('v3', chapter, text),
    'kind': part == 'wondered' ? 'prompt' : 'paragraph',
    'author': 'agent',
    'fields': {'part': part, 'chapter': chapter, 'kept': 14, ...fields},
  };

  static Json _drawn(String kind, String plain, Json model, {Json? rests}) =>
      _block(
        'picture',
        plain,
        agent: true,
        from: (rests?['sources'] as List?)?.cast<Json>() ?? const [],
        fields: {
          'surface': 'kept',
          'plain': plain,
          'source': rests == null ? 'reading' : 'quoted',
          if (rests != null) ...(rests['fields'] as Json),
          'messages': [
            {
              'version': '1.0',
              'createSurface': {
                'surfaceId': 'kept',
                'catalogId': stageCatalogId,
                'components': [stageRoot(kind)],
                'dataModel': model,
              },
            },
          ],
        },
      );

  void _page(
    String id,
    String title,
    List<Json> blocks, {
    String kind = 'page',
    String? book,
    int? chapter,
    int hours = 1,
    bool agent = false,
  }) {
    _blocks[id] = [
      for (final (i, block) in blocks.indexed) {...block, 'id': '$id-$i'},
    ];
    _pages[id] = {
      'id': id,
      'title': title,
      'kind': kind,
      if (kind != 'book') 'kindCanChange': true,
      'book': ?book,
      'chapter': ?chapter,
      'layout': 'plain',
      'author': agent ? 'agent' : 'reader',
      'revision': 1,
      'createdAt': start - hours * _hour,
      'updatedAt': start - hours * _hour,
    };
  }

  void _fill() {
    _page('mara', 'Mara', kind: 'person', book: 'test', chapter: 1, hours: 30, [
      _block(
        'paragraph',
        'The mapmaker’s daughter. She counts tides the way other people count money.',
      ),
      _line(
        'test',
        1,
        'Mara traced the tide lines on the map, counting the hours as her mother had taught her.',
      ),
      _block('list', 'Trusts the map before she trusts people'),
      _block('list', 'Hasn’t said what happened to her mother'),
    ]);
    _page(
      'keeper',
      'The ferryman',
      kind: 'person',
      book: 'test',
      chapter: 2,
      hours: 28,
      [
        _block(
          'paragraph',
          'Knows the river without a map. Never gives his name.',
        ),
      ],
    );
    _page(
      'hours',
      'Tides as a clock',
      kind: 'idea',
      book: 'test',
      chapter: 1,
      hours: 26,
      [
        _block(
          'paragraph',
          'Nobody in this book looks at a watch. They look at the water.',
        ),
        _line(
          'test',
          1,
          'Mara traced the tide lines on the map, counting the hours as her mother had taught her.',
        ),
        _block(
          'paragraph',
          'So being late here means being underwater.',
          agent: true,
        ),
      ],
    );
    _page(
      'trust',
      'Why Mara trusts the map',
      kind: 'idea',
      book: 'test',
      chapter: 1,
      hours: 2,
      [
        _block(
          'paragraph',
          'The map is the only thing her mother left behind, so doubting it feels like doubting her.',
          spans: [
            {'end': 11, 'marks': <String, dynamic>{}},
            {
              'end': 25,
              'marks': {'bold': true},
            },
          ],
        ),
        _line(
          'test',
          1,
          'Mara traced the tide lines on the map, counting the hours as her mother had taught her.',
        ),
        _block('heading', 'What the map gets wrong', fields: {'level': 2}),
        _block('list', 'The bridge isn’t there any more'),
        _block('list', 'The river is wider now', agent: true),
        _block('list', 'Low tide comes an hour later than it says'),
        _block('prompt', 'Would she rather be lost than ask?'),
        _drawn(
          'Ties',
          'Mara trusts the map. The map was her mother’s. The ferryman doubts it.',
          {
            'title': 'What holds her to the map',
            'nodes': [
              {'id': 'mara', 'name': 'Mara', 'detail': 'Follows it'},
              {'id': 'map', 'name': 'The map', 'detail': 'Out of date'},
              {'id': 'mother', 'name': 'Her mother', 'detail': 'Drew it'},
            ],
            'links': [
              {'from': 'mara', 'to': 'map', 'label': 'trusts', 'kind': 'trust'},
              {
                'from': 'mother',
                'to': 'map',
                'label': 'drew',
                'kind': 'family',
              },
            ],
            'focus': '',
            'shape': 'web',
            'blanks': <String>[],
            'lit': <String>[],
          },
          rests: {
            'fields': {
              'chapter': 1,
              'quote':
                  'Mara traced the tide lines on the map, counting the hours as her mother had taught her.',
            },
            'sources': _line(
              'test',
              1,
              'Mara traced the tide lines on the map, counting the hours as her mother had taught her.',
            )['sources'],
          },
        ),
        _block('character', 'Mara', fields: {'id': 'mara'}),
      ],
    );
    _page(
      'gate',
      'What the gate is for',
      kind: 'question',
      book: 'test',
      chapter: 2,
      hours: 50,
      [
        _block(
          'paragraph',
          'It keeps the river out at high tide. It also keeps people in.',
        ),
        _block('prompt', 'Who has the second key?'),
      ],
    );
    _page('later', 'If the ferry stops', book: 'test', chapter: 3, hours: 60, [
      _block('paragraph', 'Something I wrote after peeking ahead.'),
    ]);

    _page(
      'pull',
      'Why there are two tides a day',
      kind: 'idea',
      book: 'v3',
      chapter: 1,
      hours: 5,
      [
        _block(
          'paragraph',
          'The Moon pulls hardest on the near side, so the water bulges there. It bulges on the far side too, because the Moon pulls the Earth away from it.',
        ),
        _drawn(
          'Ties',
          'The Moon pulls the near water, then the Earth, then the far water, and the Earth turns through both bulges.',
          {
            'title': 'One day, two high tides',
            'nodes': [
              {'id': 'moon', 'name': 'Moon', 'detail': 'Pulls'},
              {'id': 'near', 'name': 'Near bulge', 'detail': 'First high tide'},
              {'id': 'earth', 'name': 'Earth', 'detail': 'Turns once a day'},
              {'id': 'far', 'name': 'Far bulge', 'detail': 'Second high tide'},
            ],
            'links': [
              {
                'from': 'moon',
                'to': 'near',
                'label': 'pulls most',
                'kind': 'cause',
              },
              {
                'from': 'near',
                'to': 'earth',
                'label': 'turns under',
                'kind': 'cause',
              },
              {
                'from': 'earth',
                'to': 'far',
                'label': 'leaves behind',
                'kind': 'cause',
              },
            ],
            'focus': '',
            'shape': 'ring',
            'blanks': <String>[],
            'lit': <String>[],
          },
        ),
        _line(
          'v3',
          1,
          'As the Moon pulls on the ocean, the level of the water changes.',
        ),
        _block(
          'table',
          'Spring and neap tides',
          fields: {
            'cells': [
              ['Tide', 'When', 'Range'],
              ['Spring', 'New and full moon', 'Large'],
              ['Neap', 'Half moon', 'Small'],
            ],
          },
        ),
        _block('ordered', 'Find the Moon'),
        _block('ordered', 'Count six hours'),
        _block('ordered', 'Check the shape of the bay'),
        _block(
          'callout',
          'A bay shaped like a funnel makes a small tide tall.',
        ),
        _block(
          'checklist',
          'Look up the tide table for the next beach walk',
          fields: {'checked': true},
        ),
        _block(
          'checklist',
          'Compare it with a different bay',
          fields: {'checked': false},
        ),
        _block('soundscape', 'Waves at low tide, recorded at dawn.'),
        _block('link', 'The shape of a bay', fields: {'id': 'bay'}),
        _block(
          'prompt',
          'Do lakes have tides?',
          fields: {'answer': 'Yes, but only a few centimetres.'},
        ),
      ],
    );
    _page('bay', 'The shape of a bay', book: 'v3', chapter: 2, hours: 20, [
      _block('paragraph', 'Narrow and shallow means taller water.'),
    ]);
    _page(
      'tides',
      'A World of Tides',
      kind: 'book',
      book: 'v3',
      chapter: 3,
      hours: 80,
      agent: true,
      [
        _part('made', 'The sea keeps time better than we do.', 1),
        _part('thing', 'Pulls the near water most.', 1, {
          'name': 'The Moon',
          'thing': 'thing',
        }),
        _part('thing', 'Rises twice a day.', 1, {
          'name': 'The tide',
          'thing': 'idea',
        }),
        _part('thing', 'Grows tall where the land narrows.', 2, {
          'name': 'The tide',
          'thing': 'idea',
        }),
        _part('thing', 'Squeezes the water upwards.', 2, {
          'name': 'The bay',
          'thing': 'place',
        }),
        _part('tie', 'raises it', 1, {'one': 'The Moon', 'other': 'The tide'}),
        _part('tie', 'makes it taller', 2, {
          'one': 'The bay',
          'other': 'The tide',
        }),
        _part('wondered', 'Do lakes have tides?', 2, {
          'answer': 'Yes, but only a few centimetres.',
          'answered': {
            'sources': _line('v3', 2, 'Lakes')['sources'],
            'pages': <String>[],
            'chapter': 2,
          },
        }),
        _part('changed', 'High tide means the Moon is overhead.', 1, {
          'about': 'High tide',
          'pair': 'high',
          'side': 'before',
        }),
        _part('changed', 'The shape of the bay decides the hour.', 2, {
          'about': 'High tide',
          'pair': 'high',
          'side': 'after',
        }),
      ],
    );
    _page('loose', 'Books about water', hours: 90, [
      _block('list', 'The River Gate'),
      _block('list', 'A World of Tides'),
    ]);
    _page('long', 'Everything about tides', book: 'v3', chapter: 2, hours: 70, [
      for (var i = 0; i < 500; i++)
        switch (i % 9) {
          0 => _block('heading', 'Part ${i ~/ 9 + 1}', fields: {'level': 2}),
          4 => _block('list', 'A short point about line $i'),
          6 => _line(
            'v3',
            i ~/ 60 + 1,
            'As the Moon pulls on the ocean, the level of the water changes.',
          ),
          8 => _block('prompt', 'What would line $i look like at low tide?'),
          _ => _block(
            'paragraph',
            'Line $i. The water comes in, waits, and goes out again, and the shore keeps a record of each visit.',
            agent: i % 5 == 0,
          ),
        },
    ]);
  }

  Json _card(String id, {String? found}) {
    final blocks = _blocks[id] ?? const [];
    return {
      ..._pages[id]!,
      'preview': blocks
          .where((block) => (block['text'] as String).isNotEmpty)
          .take(2)
          .map((block) => block['text'])
          .join(' '),
      'found': ?found,
    };
  }

  List<Json> get _recent => [for (final id in _pages.keys) _card(id)]
    ..sort((a, b) => (b['updatedAt'] as int).compareTo(a['updatedAt'] as int));

  Json _home(List<Json> books) {
    final entries = [
      for (final book in books)
        (
          book,
          _recent.where((page) => page['book'] == book['id']).toList(),
          _scraps(book['id'] as String).length,
        ),
    ].where((entry) => entry.$2.isNotEmpty || entry.$3 > 0);
    return {
      'recent': _recent.take(12).toList(),
      'books': [
        for (final (book, pages, notes) in entries)
          {
            'book': book['id'],
            'title': book['title'],
            'pages': pages.length,
            'notes': notes,
            'updatedAt': pages.firstOrNull?['updatedAt'] ?? start,
          },
      ],
      if (_pages.containsKey('gate'))
        'worthKnowing': {
          'text': 'Who has the second key?',
          'change': 'tidy',
          'page': 'gate',
          'first': true,
        },
    };
  }

  List<Json> _scraps(String book) {
    if (empty) return const [];
    final filed = {
      for (final blocks in _blocks.values)
        for (final block in blocks)
          for (final source in (block['sources'] as List).cast<Json>())
            source['id'],
    };
    Json scrap(
      String id,
      String kind,
      int chapter, {
      String quote = '',
      String text = '',
      bool placed = true,
    }) => {
      'id': id,
      'kind': kind,
      'quote': quote,
      'text': text,
      'chapter': chapter,
      if (placed) ...{'href': 'a', 'start': 14, 'end': 14 + quote.length},
      'createdAt': start - _hour,
    };
    return [
      for (final note in sources(book))
        scrap(
          note['id'] as String,
          note['kind'] as String,
          note['chapter'] as int,
          quote: note['quote'] as String,
          text: (note['body'] as String).split('\n\n#').first,
        ),
      if (book == 'test') ...[
        for (final (i, line) in const [
          'The key was colder than the river.',
          'She had never seen the water stand so still.',
          'Nobody crosses twice in one tide.',
          'The gate had no lock on this side.',
          'He rowed as if the river owed him something.',
        ].indexed)
          scrap('mark$i', 'highlight', 2, quote: line),
        scrap(
          'asked',
          'question',
          2,
          text: 'Is the ferryman the one who took the bridge down?',
          placed: false,
        ),
      ],
      if (book == 'v3')
        scrap(
          'moon',
          'highlight',
          1,
          quote:
              'As the Moon pulls on the ocean, the level of the water changes.',
        ),
    ].where((scrap) => !filed.contains(scrap['id'])).toList();
  }

  Json _journal(String book, List<Json> books) {
    final pages = _recent.where((page) => page['book'] == book).toList();
    final scraps = _scraps(book);
    return {
      'book': book,
      'title':
          books.where((b) => b['id'] == book).firstOrNull?['title'] ?? book,
      'pages': pages,
      'pageCount': pages.length,
      'questions': [
        for (final page in pages)
          if (page['id'] != 'long' && page['kind'] != 'book')
            for (final block in _blocks[page['id']]!)
              if (block['kind'] == 'prompt' &&
                  ((block['fields'] as Json)['answer'] ?? '') == '')
                {
                  'page': page['id'],
                  'title': page['title'],
                  'block': block['id'],
                  'text': block['text'],
                  'chapter': ?page['chapter'],
                },
      ],
      'scraps': scraps,
      'scrapCount': scraps.length,
    };
  }

  Json _whole(String id) {
    Json link(String page, Json block) => {
      'page': page,
      'title': _pages[page]?['title'] ?? '',
      'kind': _pages[page]?['kind'] ?? 'page',
      'block': block['id'],
      'text': block['text'],
    };
    return {
      'page': _card(id),
      'blocks': _blocks[id],
      'links': [
        for (final block in _blocks[id]!)
          if ((block['fields'] as Json)['id'] case final String to)
            if (_pages.containsKey(to)) link(to, block),
      ],
      'linkedFrom': [
        for (final MapEntry(key: from, value: blocks) in _blocks.entries)
          for (final block in blocks)
            if ((block['fields'] as Json)['id'] == id) link(from, block),
      ],
      if (_way.layout != 'plain' && _pages[id]?['kind'] != 'book')
        'shownAs': _way.layout,
    };
  }

  Json _pairs(String id, List<Json> books) {
    if (!const {'hours', 'bay'}.contains(id) || _unpaired.contains('tides')) {
      return const {};
    }
    Json side(
      String page,
      String block,
      String book,
      int chapter,
      String said,
    ) => {
      'page': page,
      'block': block,
      'book': book,
      'bookTitle': _title(books, book) ?? 'Another book',
      'quote': said,
      'chapter': chapter,
    };
    final gate = side(
      'hours',
      'hours-1',
      'test',
      1,
      'Mara traced the tide lines on the map, counting the hours as her mother had taught her.',
    );
    final tides = side(
      'bay',
      'bay-0',
      'v3',
      2,
      'In a narrow bay the water has nowhere to go but up.',
    );
    return {
      'pairs': [
        {
          'id': 'tides',
          'why':
              'Mara counts what this chapter measures: how long the water takes to climb.',
          'here': id == 'hours' ? gate : tides,
          'there': id == 'hours' ? tides : gate,
        },
      ],
    };
  }

  String? _title(List<Json> books, Object? id) =>
      books.where((book) => book['id'] == id).firstOrNull?['title'] as String?;

  Json _told(List<Json> books) {
    final page = _pages.containsKey('mara') ? _whole('mara') : null;
    return _way.told(page, _title(books, _pages['mara']?['book']));
  }

  PagesReply? _keeping(
    String method,
    List<String> parts,
    Json input,
    List<Json> books,
  ) {
    switch ((method, parts)) {
      case ('GET', []):
        break;
      case ('PUT', []):
        _way.layout = input['layout'] as String;
      case ('POST', ['rules']):
        final id = input['id'] as String? ?? 'rule-${_turn++}';
        _way.put(input, id, _title(books, input['book']));
      case ('PUT', ['rules', final id]):
        _way.put(input, id, _title(books, input['book']));
      case ('DELETE', ['rules', final id]):
        _way.remove(id);
      case ('POST', ['trial']):
        return _ok(_way.ask(input, _blocks[input['page']] ?? const []));
      case ('DELETE', ['trial']):
        _way.trial = null;
      case ('POST', ['trial', 'keep']):
        final id = _way.trial?['page'] as String?, page = _pages[id];
        if (id == null || page == null) return _missing;
        final change = 'way-${_turn++}';
        _before[change] = (page, _blocks[id]!);
        _blocks[id] = _way.keep()!;
        _pages[id] = {...page, 'revision': (page['revision'] as int) + 1};
        return _ok({'way': _told(books), 'change': change});
      default:
        return null;
    }
    return _ok(_told(books));
  }

  Json _change(String page, String id) => {
    'id': id,
    'origin': 'reader',
    'createdAt': start,
    for (final count in const [
      'added',
      'changed',
      'moved',
      'removed',
      'pagesAdded',
      'pagesRemoved',
    ])
      count: 0,
    'restyled': false,
    'pages': <Object>[],
  };

  Json _touched(String id, String change, Iterable<Object?> touched) => {
    'page': _card(id),
    'change': _change(id, change),
    'blocks': [
      for (final block in _blocks[id]!)
        if (touched.contains(block['id'])) block,
    ],
  };

  static PagesReply _ok(Object body) => (body: body, status: 200);
  static const _missing = (
    body: {'code': 'notebook_page_not_found'},
    status: 404,
  );

  PagesReply? reply(
    String method,
    String path,
    Json input,
    Map<String, String> query,
    List<Json> books,
  ) {
    final parts = path.split('/');
    if (parts.length < 2 || parts.first != 'me' || parts[1] != 'notebook') {
      return null;
    }
    switch ((method, parts.skip(2).toList())) {
      case ('GET', []):
        return _ok(_home(books));
      case ('GET', ['books', final book]):
        return _ok(_journal(book, books));
      case (_, ['way', ...final rest]):
        return _keeping(method, rest, input, books);
      case ('GET', ['pages']):
        return _ok({'pages': _find(query)});
      case ('POST', ['pages']):
        return _make(input);
      case ('GET', ['pages', final id]):
        return _pages.containsKey(id)
            ? _ok({..._whole(id), ..._pairs(id, books)})
            : _missing;
      case ('DELETE', ['pairs', final id]):
        _unpaired.add(id);
        return (body: const <String, dynamic>{}, status: 204);
      case ('DELETE', ['pages', final id]):
        if (!_pages.containsKey(id)) return _missing;
        final card = _card(id);
        _gone['gone-$id'] = (_pages.remove(id)!, _blocks.remove(id)!);
        return _ok({
          'page': card,
          'change': _change(id, 'gone-$id'),
          'blocks': <Object>[],
        });
      case ('GET', ['pages', final id, 'changes']):
        return _pages.containsKey(id) ? _ok({'changes': _past(id)}) : _missing;
      case ('POST', ['pages', _, 'changes', final change, 'undo']):
        return _undone(change);
      case ('POST' || 'PATCH', ['pages', final id, ...]):
        return _pages.containsKey(id) ? _edit(id, input) : _missing;
      case ('POST', ['changes', final change, 'undo']):
        return _undone(change);
    }
    return null;
  }

  List<Json> _past(String id) => [
    for (final MapEntry(key: change, value: (page, _)) in _before.entries)
      if (page['id'] == id)
        {
          ..._change(id, change),
          'origin': 'talk',
          'summary': 'Added what you said about ${page['title']}',
        },
    {
      ..._change(id, 'made-$id'),
      'origin': _pages[id]!['author'] == 'agent' ? 'tidy' : 'reader',
      'createdAt': _pages[id]!['createdAt'],
      'pagesAdded': 1,
    },
  ];

  PagesReply _undone(String change) {
    if (_gone.remove(change) case (final page, final blocks)?) {
      _pages[page['id'] as String] = page;
      _blocks[page['id'] as String] = blocks;
    }
    final back = undo(change);
    return _ok({
      'change': _change('', 'undo-$change'),
      'pages': [if (back != null) _card(back.page)],
      'removed': <Object>[],
      'kept': <Object>[],
    });
  }

  List<Json> _find(Map<String, String> query) {
    final words = (query['q'] ?? '').toLowerCase();
    return [
      for (final page in _recent)
        if (query['book'] == null || query['book'] == page['book'])
          if (words.isEmpty)
            page
          else if ((page['title'] as String).toLowerCase().contains(words))
            page
          else if (_blocks[page['id']]!
                  .where(
                    (block) =>
                        (block['text'] as String).toLowerCase().contains(words),
                  )
                  .firstOrNull
              case final block?)
            _card(page['id'] as String, found: block['text'] as String),
    ];
  }

  PagesReply _make(Json input) {
    final id = input['id'] as String;
    if (!_pages.containsKey(id)) {
      _page(
        id,
        input['title'] as String? ?? '',
        const [],
        kind: input['kind'] as String? ?? 'page',
        book: input['book'] as String?,
        hours: 0,
      );
    }
    return (
      body: _touched(id, input['operationId'] as String, const []),
      status: 201,
    );
  }

  List<Json> lines(String id) => _blocks[id] ?? const [];

  ({String page, String change, int revision})? write(
    String id,
    List<Json> operations,
  ) {
    final page = _pages[id];
    if (page == null) return null;
    final change = 'talk-${_turn++}';
    _before[change] = (page, _blocks[id]!);
    _edit(id, {
      'operationId': change,
      'revision': page['revision'],
      'operations': operations,
    }, author: 'agent');
    return (page: id, change: change, revision: _pages[id]!['revision'] as int);
  }

  ({String page, String change, int revision})? undo(String change) {
    final kept = _before.remove(change);
    final id = kept?.$1['id'] as String?;
    if (kept == null || id == null || !_pages.containsKey(id)) return null;
    final revision = (_pages[id]!['revision'] as int) + 1;
    _pages[id] = {...kept.$1, 'revision': revision};
    _blocks[id] = kept.$2;
    return (page: id, change: 'undo-$change', revision: revision);
  }

  PagesReply _edit(String id, Json input, {String author = 'reader'}) {
    final page = _pages[id]!;
    if (input['revision'] != page['revision']) {
      return (body: {'code': 'notebook_changed', ..._whole(id)}, status: 409);
    }
    final blocks = [..._blocks[id]!];
    final revision = (page['revision'] as int) + 1;
    var title = page['title'], kind = page['kind'];
    final touched = <Object?>{};
    int place(Json op) {
      final beside = op['after'] ?? op['before'];
      final at = blocks.indexWhere((block) => block['id'] == beside);
      if (beside == null || at < 0) return blocks.length;
      return op['after'] == null ? at : at + 1;
    }

    for (final op in (input['operations'] as List).cast<Json>()) {
      final target = op['block'];
      final at = blocks.indexWhere((block) => block['id'] == target);
      switch (op['type']) {
        case 'insert':
          final block = target as Json;
          touched.add(block['id']);
          blocks.insert(place(op), {
            'text': '',
            'depth': 0,
            'fields': <String, dynamic>{},
            'spans': <Object>[],
            'sources': <Object>[],
            ...block,
            'author': author,
            'revision': revision,
          });
        case 'change' when at >= 0:
          touched.add(target);
          blocks[at] = {
            ...blocks[at],
            for (final entry in op.entries)
              if (entry.key != 'type' && entry.key != 'block')
                entry.key: entry.value,
            'author': author,
            'revision': revision,
          };
        case 'move' when at >= 0:
          final moved = blocks.removeAt(at);
          blocks.insert(place(op), moved);
        case 'remove' when at >= 0:
          blocks.removeAt(at);
        case 'title':
          title = op['title'];
        case 'kind':
          kind = op['kind'];
      }
    }
    _blocks[id] = blocks;
    _pages[id] = {
      ...page,
      'title': title,
      'kind': kind,
      'revision': revision,
      'updatedAt': DateTime.now().millisecondsSinceEpoch,
    };
    return _ok(_touched(id, '${input['operationId']}-${_turn++}', touched));
  }
}
