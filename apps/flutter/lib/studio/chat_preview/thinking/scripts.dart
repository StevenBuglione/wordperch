import '../../../data/api.dart' show Json;
import '../../sample_chapter.dart';
import '../answered.dart';

sealed class ScriptedWork {
  const ScriptedWork(this.at);
  final int at;
}

class Thought extends ScriptedWork {
  const Thought(super.at, this.words);
  final String words;
}

class Lookup extends ScriptedWork {
  const Lookup(
    super.at, {
    required this.tool,
    required this.doing,
    required this.done,
    required this.ends,
    this.end = 'done',
    this.found,
  });
  final String tool, doing, done, end;
  final int ends;
  final String? found;
}

typedef Moment = ({int at, Json part});

class ThinkingScript {
  const ThinkingScript({
    required this.question,
    required this.items,
    required this.answers,
    required this.body,
    this.cited,
    this.next = const [],
    this.summary = false,
    this.stops,
    this.problem = _stop,
    this.parts,
  });
  final List<Json>? parts;
  static const _stop = (
    code: 'ai_task_stopped',
    text: 'Stopped. Nothing more will be sent.',
  );
  final ({String code, String text}) problem;
  final String question, body;
  final List<ScriptedWork> items;
  final int answers;
  final String? cited;
  final List<String> next;
  final bool summary;
  final int? stops;

  Json _call(Lookup look, {required bool over}) => {
    'type': 'tool_call',
    'callId': '${look.tool}-${look.at}',
    'tool': look.tool,
    'label': over ? look.done : look.doing,
    'state': over ? look.end : 'running',
    if (over && look.found != null) 'result': look.found,
  };

  List<Moment> get moments => [
    for (final item in items)
      ...switch (item) {
        Thought(:final at, :final words) => [
          for (final (i, word) in words.split(' ').indexed)
            (
              at: at + i * 45,
              part: {
                'type': 'reasoning',
                'text': '$word ',
                'source': summary ? 'summary' : 'raw',
              },
            ),
        ],
        final Lookup look => [
          (at: look.at, part: _call(look, over: false)),
          (at: look.ends, part: _call(look, over: true)),
        ],
      },
  ]..sort((a, b) => a.at.compareTo(b.at));

  List<Json> saved({int? until}) {
    final end = until ?? answers;
    final parts = <Json>[];
    for (final (:at, :part) in moments) {
      if (at > end) break;
      final last = parts.lastOrNull;
      if (part['type'] == 'reasoning' && last?['type'] == 'reasoning') {
        last!['text'] = '${last['text']}${part['text']}';
        continue;
      }
      final before = parts.indexWhere(
        (one) => one['callId'] != null && one['callId'] == part['callId'],
      );
      before < 0 ? parts.add({...part}) : parts[before] = part;
    }
    for (final part in parts.where((part) => part['state'] == 'running')) {
      part
        ..['state'] = 'failed'
        ..['result'] = 'Not finished';
    }
    if (parts.where((part) => part['type'] == 'reasoning').firstOrNull
        case final first?) {
      first['seconds'] = (end / 1000).round();
    }
    return parts;
  }
}

class ThinkingReplay {
  const ThinkingReplay(this.script, {this.until});
  final ThinkingScript script;
  final int? until;
}

const _question = 'Who drew the second map?';

const _body =
    'The book hasn’t said, but it points towards Mara’s mother.\n\n'
    'She always drew a compass rose in the corner of a map. On this one the corner is a small square of clean paper, as if something was left out on purpose. And Jory knew exactly who each sheet was for, so he had seen both of them before.\n\n'
    'Keep an eye on that empty corner.';

const _sheets = Thought(
  1100,
  'Jory says there were two sheets in the box, one for the pilot and one for the keeper.',
);
const _box = Thought(
  2500,
  'He never says who drew them, so the drawing has to be the clue.',
);
const _corner = Thought(
  5400,
  'The corner where her mother always drew a compass rose is blank.',
);
const _purpose = Thought(
  6700,
  'So she either didn’t draw this one, or she left it out on purpose.',
);
const _open = Thought(
  8700,
  'I should say what the book shows and leave the answer open.',
);

const _first = Lookup(
  3300,
  tool: 'get_chapter',
  doing: 'Reading chapter 1',
  done: 'Read chapter 1',
  ends: 4500,
);
const _second = Lookup(
  4600,
  tool: 'get_chapter',
  doing: 'Reading chapter 2',
  done: 'Read chapter 2',
  ends: 5300,
);
const _third = Lookup(
  7600,
  tool: 'get_chapter',
  doing: 'Reading chapter 3',
  done: 'Read chapter 3',
  ends: 8600,
);
const _later = Lookup(
  7600,
  tool: 'get_chapter',
  doing: 'Reading chapter 3',
  done: 'Reading chapter 3',
  ends: 8000,
  end: 'refused',
  found: 'You haven\'t read that far yet',
);

const _scripts = <String, ThinkingScript>{
  'thinking': ThinkingScript(
    question: _question,
    items: [_sheets, _box, _first, _second, _corner, _purpose, _third, _open],
    answers: 10200,
    body: _body,
    cited: riverLine,
    next: ['Why would she leave it out?'],
  ),
  'refused': ThinkingScript(
    question: _question,
    items: [_sheets, _box, _first, _second, _corner, _purpose, _later, _open],
    answers: 10200,
    body: _body,
    cited: riverLine,
    next: ['Why would she leave it out?'],
  ),
  'summary': ThinkingScript(
    question: _question,
    summary: true,
    items: [
      Thought(1400, 'Looking for what the book says about the second map.'),
      _first,
      _second,
      Thought(5400, 'Comparing the empty corner with her mother’s habit.'),
      _third,
    ],
    answers: 9400,
    body: _body,
    cited: riverLine,
    next: ['Why would she leave it out?'],
  ),
  'steps': ThinkingScript(
    question: _question,
    items: [
      Lookup(
        900,
        tool: 'search_book',
        doing: 'Searching the book for “second map”',
        done: 'Searched the book for “second map”',
        ends: 2200,
        found: '2 matches',
      ),
      Lookup(
        2300,
        tool: 'get_chapter',
        doing: 'Reading chapter 1',
        done: 'Read chapter 1',
        ends: 4200,
      ),
      Lookup(
        4300,
        tool: 'get_chapter',
        doing: 'Reading chapter 3',
        done: 'Read chapter 3',
        ends: 6200,
      ),
    ],
    answers: 6800,
    body: _body,
    cited: riverLine,
    next: ['Why would she leave it out?'],
  ),
  'stopped': ThinkingScript(
    question: _question,
    items: [_sheets, _box, _first, _second, _corner, _purpose, _third, _open],
    answers: 10200,
    stops: 7000,
    body: _body,
  ),
  'failed': ThinkingScript(
    question: _question,
    items: [_sheets, _box, _first],
    answers: 10200,
    stops: 5000,
    problem: (
      code: 'ai_provider_failed',
      text: 'The model didn’t answer. Try again in a moment.',
    ),
    body: '',
  ),
  'voice': ThinkingScript(
    question: 'Why does the old map matter so much?',
    items: [
      Thought(1000, 'The map is the first thing Mara trusts, before anyone.'),
      _first,
      Thought(
        4700,
        'It still shows the little bridge, and the bridge has gone.',
      ),
      Lookup(
        6000,
        tool: 'get_chapter',
        doing: 'Reading chapter 2',
        done: 'Read chapter 2',
        ends: 7200,
      ),
      Thought(
        7400,
        'So the map is the first thing in the story that turns out to be wrong.',
      ),
    ],
    answers: 9000,
    body: '',
  ),
  'picture': ThinkingScript(
    question: 'Why aren’t they speaking?',
    items: [
      Lookup(
        500,
        tool: 'get_chapter',
        doing: 'Reading chapter 5',
        done: 'Read chapter 5',
        ends: 3000,
      ),
      Thought(3100, 'Neither of them says a word to the other after the fire.'),
    ],
    answers: 9000,
    body: '',
  ),
};

final _drawn = answeredChats.firstWhere((chat) => chat.id == 'card');

final thinkingScripts = <String, ThinkingScript>{
  ..._scripts,
  'card': ThinkingScript(
    question: _drawn.question,
    items: const [
      Thought(
        700,
        'I need everyone who has come up so far, and who knows whom.',
      ),
      Lookup(
        3000,
        tool: 'xray',
        doing: 'Looking up Jory',
        done: 'Looked up Jory',
        ends: 4400,
      ),
      Lookup(
        4600,
        tool: 'get_chapter',
        doing: 'Reading chapter 5',
        done: 'Read chapter 5',
        ends: 6200,
      ),
      Lookup(
        6400,
        tool: 'show',
        doing: 'Drawing a picture',
        done: 'Drew a picture',
        ends: 7800,
      ),
    ],
    answers: 8200,
    body: _drawn.parts.first['text'] as String,
    parts: _drawn.parts,
  ),
};
