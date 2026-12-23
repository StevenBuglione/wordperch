import 'agent.dart';
import 'dracula.dart';
import 'story_data.dart';

abstract final class Scenes {
  static const page = 'page';

  static const titles = <String, (String, String)>{
    'home': ('Start here', 'A book page made of live cards'),
    'recap': ('Previously on', 'A story you tap through'),
    'living': ('Living page', 'One slider moves everything'),
    'person': ('Character', 'See someone change'),
    'quiz': ('Quiz', 'The server keeps the answers'),
    'whatif': ('What if?', 'Branch the plot'),
    'deck': ('Remember it', 'Flip and swipe'),
    'plan': ('Finish it', 'Drag to change the date'),
    'mixer': ('What’s next', 'Mix a mood, get a book'),
    'chat': ('Chat', 'Answers you can touch'),
  };

  static Message _book(String detail) => part('book', 'BookHeader', {
    'title': 'Dracula',
    'detail': detail,
    'cover': draculaCover,
  });

  static Message _root(List<String> children, {List<String> dock = const []}) =>
      part('root', 'Page', {
        'cover': draculaCover,
        'children': children,
        'dock': dock,
      });

  static Future<void> play(MockAgent agent, String scene) async {
    switch (scene) {
      case 'recap':
        agent.open(
          page,
          [
            part('root', 'Recap', {
              'pages': at('/pages'),
              'page': at('/page'),
              'closing': 'Continue Chapter 13',
              'onDone': event('open', {'scene': 'home'}),
            }),
          ],
          {'pages': recapPages, 'page': 0},
        );
      case 'living':
        await _living(agent);
      case 'person':
        await _person(agent);
      case 'quiz':
        _quiz(agent);
      case 'whatif':
        _whatIf(agent);
      case 'deck':
        agent.open(
          page,
          [
            _root(['title', 'deck']),
            part('title', 'Heading', {'text': 'Do you remember?'}),
            part('deck', 'Deck', {
              'cards': at('/cards'),
              'index': at('/index'),
              'knew': at('/knew'),
              'onSort': event('sort', {
                'index': at('/index'),
                'knew': at('/knew'),
              }),
            }),
          ],
          {'cards': deckCards, 'index': 0, 'knew': false},
        );
      case 'plan':
        agent.open(
          page,
          [
            _root(['book', 'plan', 'pace']),
            _book('Bram Stoker\n5 hours 12 minutes left'),
          ],
          {'minutes': 20, 'left': 312, 'today': '2026-12-22', 'started': false},
        );
        await agent.stream(page, [planPart()]);
      case 'mixer':
        agent.open(
          page,
          [
            _root(['title', 'mixer']),
            part('title', 'Heading', {'text': 'What are you in the mood for?'}),
            part('mixer', 'MoodMixer', {
              'books': at('/books'),
              'moods': at('/moods'),
              'levels': at('/levels'),
              'chosen': at('/chosen'),
              'onChoose': event('choose', {'title': at('/chosen')}),
            }),
          ],
          {
            'books': nextBooks,
            'moods': moods,
            'levels': {'dread': .7, 'heart': .45, 'strange': .7, 'long': .35},
            'chosen': '',
          },
        );
      default:
        agent.open(
          page,
          [
            _root(['book', 'tiles']),
            _book('Bram Stoker\nYou’re in Chapter 13'),
            part('tiles', 'TileGrid', {
              'tiles': at('/tiles'),
              'chosen': at('/chosen'),
              'onOpen': event('open', {'scene': at('/chosen')}),
            }),
          ],
          {'tiles': homeTiles, 'chosen': ''},
        );
    }
  }

  static Message planPart() => part('plan', 'FinishPlan', {
    'minutes': at('/minutes'),
    'left': at('/left'),
    'today': at('/today'),
    'started': at('/started'),
    'onStart': event('remind', {'minutes': at('/minutes')}),
  });

  static Message peoplePart(String title) => part('people', 'Constellation', {
    'title': title,
    'people': at('/people'),
    'bonds': at('/bonds'),
    'chapter': at('/chapter'),
    'focus': at('/focus'),
  });

  static Message mapPart() => part('map', 'Journey', {
    'stops': at('/stops'),
    'chapter': at('/chapter'),
  });

  static Message moodPart() => part('mood', 'Tide', {
    'beats': at('/beats'),
    'chapter': at('/chapter'),
    'place': at('/place'),
  });

  static Message scrubber() => part('scrubber', 'ChapterScrubber', {
    'chapter': at('/chapter'),
    'place': at('/place'),
    'total': draculaTotal,
    'names': at('/names'),
  });

  static Map<String, Object?> book(int chapter, [String? focus]) => {
    'chapter': chapter,
    'place': draculaPlace,
    'focus': focus,
    'people': draculaPeople,
    'bonds': draculaBonds,
    'stops': draculaStops,
    'beats': draculaBeats,
    'names': draculaNames,
  };

  static Future<void> _living(MockAgent agent) async {
    agent.open(page, [
      _root(['book', 'people', 'map', 'mood'], dock: ['scrubber']),
      _book('Bram Stoker\nYou’re in Chapter 13'),
    ], book(1));
    await agent.stream(page, [
      peoplePart('Everyone so far'),
      scrubber(),
      mapPart(),
      moodPart(),
    ], gap: 300);
    for (var c = 2; c <= draculaPlace; c++) {
      await Future<void>.delayed(const Duration(milliseconds: 260));
      agent.put(page, '/chapter', c);
    }
  }

  static List<Message> minaParts() => [
    part('mina', 'Portrait', {
      'name': 'Mina Murray',
      'role': 'Schoolmistress, and keeper of the record',
      'person': 'mina',
      'states': minaStates,
      'chapter': at('/chapter'),
    }),
    part('seen', 'Presence', {
      'title': 'When she’s on the page',
      'levels': minaLevels,
      'person': 'mina',
      'chapter': at('/chapter'),
      'place': at('/place'),
    }),
  ];

  static Future<void> _person(MockAgent agent) async {
    agent.open(page, [
      _root(['mina', 'seen', 'quote']),
      ...minaParts(),
    ], book(5));
    await agent.stream(page, [
      part('quote', 'Passage', {
        'text':
            'I am longing to be with you, and by the sea, where we can talk together freely and build our castles in the air.',
        'mark': 'build our castles in the air',
        'source': 'Mina to Lucy, Chapter 5',
      }),
    ]);
  }

  static void _quiz(MockAgent agent) {
    final marks = <Object?>[];
    var number = 0;
    Map<String, Object?> ask() {
      final q = quizQuestions[number];
      return {
        'question': q['question'],
        'options': q['options'],
        'picked': -1,
        'answer': -1,
        'note': '',
        'number': number + 1,
        'total': quizQuestions.length,
        'marks': [...marks],
      };
    }

    agent.onAction = (name, context) async {
      if (name == 'answer') {
        await Future<void>.delayed(const Duration(milliseconds: 620));
        final q = quizQuestions[number];
        marks.add(context['picked'] == q['answer']);
        agent.put(page, '/quiz/note', q['note']);
        agent.put(page, '/quiz/marks', [...marks]);
        agent.put(page, '/quiz/answer', q['answer']);
      } else if (name == 'next') {
        number++;
        if (number < quizQuestions.length) {
          agent.put(page, '/quiz', ask());
          return;
        }
        final right = marks.where((m) => m == true).length;
        agent.update(page, [
          part('score', 'Score', {
            'right': right,
            'total': marks.length,
            'title': right == marks.length
                ? 'Van Helsing would be proud'
                : 'You’re following it well',
            'note': right == marks.length
                ? 'You haven’t missed a thing in thirteen chapters.'
                : 'The ones you missed are waiting in Remember it.',
          }),
          part('more', 'Suggestions', {
            'items': ['Remember it', 'Everyone so far'],
            'chosen': at('/chosen'),
            'onAsk': event('ask', {'text': at('/chosen')}),
          }),
          _root(['title', 'score', 'more']),
        ]);
      }
    };
    agent.open(
      page,
      [
        _root(['title', 'quiz']),
        part('title', 'Heading', {'text': 'Chapters 1 to 13'}),
        quizPart(),
      ],
      {'quiz': ask(), 'chosen': ''},
    );
  }

  static Message quizPart() => part('quiz', 'Quiz', {
    for (final key in [
      'question',
      'options',
      'picked',
      'answer',
      'note',
      'number',
      'total',
      'marks',
    ])
      key: at('/quiz/$key'),
    'onAnswer': event('answer', {'picked': at('/quiz/picked')}),
    'onNext': event('next'),
  });

  static void _whatIf(MockAgent agent) {
    agent.onAction = (name, context) async {
      if (name != 'branch') return;
      final pick = context['choice'];
      if (pick is! num) return;
      agent.update(page, [
        _root(['fork']),
      ]);
      await Future<void>.delayed(const Duration(milliseconds: 780));
      agent.update(page, [
        part('ending$pick', 'Ripples', forkEndings[pick.toInt()]),
        _root(['fork', 'ending$pick']),
      ]);
    };
    agent.open(
      page,
      [
        _root(['fork']),
        part('fork', 'Fork', {
          'scene': 'room',
          'source': 'Chapter 9, Budapest',
          'moment':
              'Jonathan gives Mina his journal, and asks her never to speak of it.',
          'choices': forkChoices,
          'picked': at('/choice'),
          'onPick': event('branch', {'choice': at('/choice')}),
        }),
      ],
      {'choice': -1},
    );
  }
}
