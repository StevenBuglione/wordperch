import '../../sample_chapter.dart';
import 'trace.dart';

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
  kind: StepKind.read,
  doing: 'Reading chapter 1',
  done: 'Read chapter 1',
  ends: 4500,
);
const _second = Lookup(
  4600,
  kind: StepKind.read,
  doing: 'Reading chapter 2',
  done: 'Read chapter 2',
  ends: 5300,
);
const _third = Lookup(
  7600,
  kind: StepKind.read,
  doing: 'Reading chapter 3',
  done: 'Read chapter 3',
  ends: 8600,
);
const _later = Lookup(
  7600,
  kind: StepKind.read,
  doing: 'Reading chapter 3',
  done: 'Left chapter 3 closed',
  ends: 8000,
  end: LookupState.refused,
  found: 'You’re on chapter 2, so it stays closed until you get there.',
);

const traceScripts = <String, TraceScript>{
  'thinking': TraceScript(
    question: _question,
    items: [_sheets, _box, _first, _second, _corner, _purpose, _third, _open],
    answers: 10200,
    body: _body,
    cited: riverLine,
    next: ['Why would she leave it out?'],
  ),
  'refused': TraceScript(
    question: _question,
    items: [_sheets, _box, _first, _second, _corner, _purpose, _later, _open],
    answers: 10200,
    body: _body,
    cited: riverLine,
    next: ['Why would she leave it out?'],
  ),
  'summary': TraceScript(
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
  'steps': TraceScript(
    question: _question,
    items: [
      Lookup(
        900,
        kind: StepKind.search,
        doing: 'Searching for “second map”',
        done: 'Searched for “second map”',
        ends: 2200,
        found: 'Found in chapters 1 and 3',
      ),
      Lookup(
        2300,
        kind: StepKind.read,
        doing: 'Reading chapter 1',
        done: 'Read chapter 1',
        ends: 4200,
      ),
      Lookup(
        4300,
        kind: StepKind.read,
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
  'stopped': TraceScript(
    question: _question,
    items: [_sheets, _box, _first, _second, _corner, _purpose, _third, _open],
    answers: 10200,
    stops: 7000,
    body: _body,
  ),
  'voice': TraceScript(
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
        kind: StepKind.read,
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
  'picture': TraceScript(
    question: 'Why aren’t they speaking?',
    items: [
      Lookup(
        500,
        kind: StepKind.read,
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
