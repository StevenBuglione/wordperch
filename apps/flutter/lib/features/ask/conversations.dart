import 'package:flutter/foundation.dart';

const assistantModels = [
  ('Sonnet 5.5', 'Claude · Everyday reading'),
  ('Opus 5.5', 'Claude · In-depth analysis'),
  ('GPT-4.1', 'ChatGPT · Quick questions'),
  ('Haiku 5.5', 'Claude · Short summaries'),
  ('GPT-5', 'ChatGPT · Complex questions'),
];
const contexts = [
  'Chapter 7 · Selection',
  'Chapter 6 · The gate',
  'Highlight · A promise',
  'Note · Trust',
  'Book · A World of Tides',
  'Image · Harbour map',
];
const variants = [
  'Jory had already kept a promise when no one was watching.\n\nIn Chapter 6 he stays at the gate after his shift ends. Giving him the key is Mara’s way of saying she noticed.',
  'Mara has seen Jory keep his word. He stayed at his post an hour beyond his watch, when he could have gone home.',
  'The key changes hands because Jory has already proven trustworthy. Staying late was his choice.',
];
const _questions = [
  'Why did Mara trust Jory?',
  'Explain this passage',
  'Catch me up',
  'Quiz me on the harbour',
  'What did Jory do to earn Mara’s trust?',
  'How does Mara know how much time is left?',
];
const _titles = [
  'Mara and the key',
  'The harbour map',
  'Before chapter seven',
  'The lesson by the river',
  'Jory’s promise',
  'Time and the tide lines',
];
const _mapAnswer =
    'She’s working out how long Jory has before the gate closes.\n\nEach tide line marks one hour. Her mother taught her to read the map like a clock.';
const _responses = [
  variants,
  [_mapAnswer],
  [
    'Mara reached the harbour just after the bell. Jory was still guarding the gate, so she gave him the key.\n\nNow the tide is rising. The marks on her map tell her how much time they have left.',
  ],
  ['What tells Mara how much time is left before the gate closes?'],
  variants,
  [_mapAnswer],
];
typedef Turn = ({String prompt, String answer});

class Thread {
  Thread(this.title, this.book, this.turns, {this.study = false});
  String title;
  final int? book;
  final List<Turn> turns;
  bool pinned = false, archived = false, unread = false;
  final bool study;
  Thread copy(String suffix) =>
      Thread('$title · $suffix', book, List.of(turns), study: study);
}

enum HistoryGroup { recent, pinned, study, archive }

class Conversations extends ChangeNotifier {
  final _threads = [
    for (final (i, title) in _titles.indexed)
      Thread(title, 0, [
        (prompt: _questions[i], answer: _responses[i].first),
      ], study: i >= 2),
  ];
  final _attachments = <String>{};
  Set<String> get attachments => Set.unmodifiable(_attachments);
  void attach(String item) {
    if (!_attachments.remove(item)) _attachments.add(item);
    notifyListeners();
  }

  HistoryGroup group = HistoryGroup.recent;
  String query = '';
  Thread? active;
  Thread get current => active ?? _threads.first;
  List<Thread> get results {
    final term = query.trim().toLowerCase();
    final hits = _threads.where(
      (t) =>
          t.archived == (group == HistoryGroup.archive) &&
          (group != HistoryGroup.pinned || t.pinned) &&
          (group != HistoryGroup.study || t.study) &&
          [
            t.title,
            for (final turn in t.turns) ...[turn.prompt, turn.answer],
          ].any((s) => s.toLowerCase().contains(term)),
    );
    return [...hits.where((t) => t.pinned), ...hits.where((t) => !t.pinned)];
  }

  void search(String text) {
    query = text;
    notifyListeners();
  }

  void filter(HistoryGroup value) {
    group = value;
    notifyListeners();
  }

  void edit(void Function(Thread) update) {
    update(current);
    notifyListeners();
  }

  void open(Thread t) {
    active = t;
    t.unread = false;
    notifyListeners();
  }

  void duplicate({bool fork = false}) {
    final copy = current.copy(fork ? 'Branch' : 'Copy');
    _threads.insert(0, copy);
    open(copy);
  }

  void remove() {
    _threads.remove(current);
    active = null;
    if (_threads.isEmpty) _threads.add(Thread('New chat', null, []));
    notifyListeners();
  }

  void start() {
    active = null;
    _attachments.clear();
    notifyListeners();
  }

  void record(int? book, String prompt, String answer, {bool follow = false}) {
    final t = active;
    if (!follow || t == null || t.book != book) {
      active = Thread(prompt, book, []);
    } else {
      _threads.remove(t);
    }
    active!.turns.add((prompt: prompt, answer: answer));
    _threads.insert(0, active!);
    notifyListeners();
  }
}
