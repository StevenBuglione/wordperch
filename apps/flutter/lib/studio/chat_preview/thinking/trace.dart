enum StepKind { read, search }

enum LookupState { running, done, refused, failed }

enum TraceState { working, answering, done, stopped }

sealed class TraceItem {
  const TraceItem(this.at);
  final int at;
}

class Thought extends TraceItem {
  const Thought(super.at, this.words);
  final String words;
}

class Lookup extends TraceItem {
  const Lookup(
    super.at, {
    required this.kind,
    required this.doing,
    required this.done,
    required this.ends,
    this.end = LookupState.done,
    this.found,
  });
  final StepKind kind;
  final String doing, done;
  final int ends;
  final LookupState end;
  final String? found;
}

class TraceStep {
  const TraceStep(this.kind, this.state, this.label, this.found);
  final StepKind kind;
  final LookupState state;
  final String label;
  final String? found;
}

typedef TraceBlock = ({List<String> thoughts, List<TraceStep> steps});
typedef TraceLine = ({String words, String spoken, bool thought});

class Trace {
  const Trace({
    required this.blocks,
    required this.line,
    required this.state,
    required this.seconds,
    required this.summary,
  });
  final List<TraceBlock> blocks;
  final TraceLine line;
  final TraceState state;
  final int seconds;
  final bool summary;

  bool get working => state == TraceState.working;
  bool get empty => blocks.isEmpty;
  bool get thought => blocks.any((block) => block.thoughts.isNotEmpty);
  Iterable<TraceStep> get steps => blocks.expand((block) => block.steps);

  String told({bool aloud = false}) {
    final looked = _looked;
    final time = aloud
        ? '$seconds ${seconds == 1 ? 'second' : 'seconds'}'
        : '$seconds s';
    final spent = state == TraceState.stopped
        ? 'Stopped after $time'
        : thought
        ? 'Thought for $time'
        : null;
    if (spent == null) return looked ?? '';
    return looked == null ? spent : '$spent${aloud ? '. ' : ' · '}$looked';
  }

  String? get _looked {
    final done = steps.where((step) => step.state == LookupState.done);
    final read = done.where((step) => step.kind == StepKind.read).toList();
    if (read.length > 1) return 'Read ${read.length} chapters';
    if (read.length == 1) return read.single.label;
    return done.isEmpty ? null : 'Searched the book';
  }
}

class TraceScript {
  const TraceScript({
    required this.question,
    required this.items,
    required this.answers,
    required this.body,
    this.cited,
    this.next = const [],
    this.summary = false,
    this.stops,
  });
  final String question, body;
  final List<TraceItem> items;
  final int answers;
  final String? cited;
  final List<String> next;
  final bool summary;
  final int? stops;

  static const hold = 1300;

  Trace at(int now, {int? stopped}) {
    final cut = stopped ?? stops;
    final halted = cut != null && now >= cut && cut < answers;
    final time = halted ? cut : now;
    final ended = halted || time >= answers;
    final seen = items.where((item) => item.at <= time).toList();
    final blocks = <TraceBlock>[];
    for (final item in seen) {
      switch (item) {
        case Thought(:final words):
          if (blocks.isEmpty || blocks.last.steps.isNotEmpty) {
            blocks.add((thoughts: [], steps: []));
          }
          blocks.last.thoughts.add(words);
        case final Lookup look:
          if (blocks.isEmpty) blocks.add((thoughts: [], steps: []));
          blocks.last.steps.add(_step(look, time, halted: halted));
      }
    }
    return Trace(
      blocks: blocks,
      line: _line(seen, time),
      state: halted
          ? TraceState.stopped
          : ended
          ? TraceState.answering
          : TraceState.working,
      seconds: ((ended && !halted ? answers : time) / 1000).round(),
      summary: summary,
    );
  }

  static TraceStep _step(Lookup look, int time, {required bool halted}) {
    if (time >= look.ends) {
      return TraceStep(look.kind, look.end, look.done, look.found);
    }
    return halted
        ? TraceStep(look.kind, LookupState.failed, look.doing, 'Not finished')
        : TraceStep(look.kind, LookupState.running, look.doing, null);
  }

  static TraceLine _line(List<TraceItem> seen, int time) {
    TraceItem? shown;
    var free = 0;
    for (final (i, item) in seen.indexed) {
      final starts = item.at > free ? item.at : free;
      final next = seen.elementAtOrNull(i + 1);
      if (next != null && next.at <= starts) continue;
      if (starts > time) break;
      shown = item;
      free = starts + hold;
    }
    return switch (shown) {
      null => (words: 'Thinking', spoken: 'Thinking', thought: false),
      Thought(:final words) => (
        words: words,
        spoken: 'Thinking',
        thought: true,
      ),
      final Lookup look => (
        words: look.end == LookupState.refused && time >= look.ends
            ? look.done
            : look.doing,
        spoken: look.end == LookupState.refused && time >= look.ends
            ? look.done
            : look.doing,
        thought: false,
      ),
    };
  }
}
