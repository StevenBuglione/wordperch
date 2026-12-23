import 'sentences.dart';
import 'wire_values.dart';

enum LookState { running, done, failed, refused, unknown }

enum ThinkingState { working, answering, done, stopped, failed }

const _reads = {
  'get_chapter',
  'recap',
  'list_chapters',
  'list_notes',
  'read_conversation',
  'read_passage',
};

sealed class ThinkingPart {
  const ThinkingPart();
}

final class Thought extends ThinkingPart {
  Thought(this.text, {required this.summary});
  static final _marks = RegExp(r'\*\*|__|`|^#+\s+', multiLine: true);
  static final _apart = RegExp(r'\n\s*\n');
  final String text;
  final bool summary;
  late final List<List<String>> paragraphs = [
    for (final piece in text.replaceAll(_marks, '').split(_apart))
      if (piece.trim().isNotEmpty) sentencesOf(piece),
  ];
  static final _ended = RegExp(r'([.!?…。！？]["”’」』)]*|\*\*)\s*$');
  String get newest {
    final all = paragraphs.expand((paragraph) => paragraph).toList();
    if (all.isEmpty) return '';
    if (_ended.hasMatch(text)) return all.last;
    return all.length < 2 ? '' : all[all.length - 2];
  }
}

final class ThinkingStep extends ThinkingPart {
  const ThinkingStep({
    required this.id,
    required this.tool,
    required this.doing,
    required this.label,
    required this.state,
    this.result,
  });

  static ThinkingStep? read(Json call, {ThinkingStep? before}) {
    final id = call['callId'], label = call['label'];
    if (id is! String || label is! String || label.isEmpty) return null;
    return ThinkingStep(
      id: id,
      tool: call['tool'] as String? ?? '',
      doing: before?.doing ?? label,
      label: label,
      state: switch (call['state']) {
        'done' => LookState.done,
        'failed' => LookState.failed,
        'refused' => LookState.refused,
        _ => LookState.running,
      },
      result: call['result'] as String?,
    );
  }

  final String id, tool, doing, label;
  final LookState state;
  final String? result;

  bool get running => state == LookState.running;
  bool get reads => _reads.contains(tool);
  bool get chapter => tool == 'get_chapter';

  ThinkingStep get interrupted => ThinkingStep(
    id: id,
    tool: tool,
    doing: doing,
    label: label,
    state: LookState.unknown,
    result: result,
  );
}

class Thinking {
  const Thinking(this.parts, {required this.state, this.seconds});

  factory Thinking.saved(Json message) {
    final found = <ThinkingPart>[];
    int? seconds;
    for (final part in items(message, 'parts')) {
      switch (part['type']) {
        case 'reasoning':
          seconds ??= part['seconds'] as int?;
          final text = part['text'] as String? ?? '';
          if (text.trim().isEmpty) continue;
          found.add(Thought(text, summary: part['source'] == 'summary'));
        case 'tool_call':
          if (ThinkingStep.read(part) case final step?) {
            found.add(step.running ? step.interrupted : step);
          }
      }
    }
    final problem = _problem(message);
    final elapsed = message['elapsedMs'] as int?;
    return switch (problem) {
      null => Thinking(found, state: ThinkingState.done, seconds: seconds),
      'ai_task_stopped' => Thinking(
        found,
        state: ThinkingState.stopped,
        seconds: elapsed == null ? seconds : wholeSeconds(elapsed),
      ),
      _ => Thinking(found, state: ThinkingState.failed, seconds: seconds),
    };
  }

  static String? _problem(Json message) {
    final part = items(
      message,
      'parts',
    ).where((part) => part['type'] == 'problem').firstOrNull;
    if (part == null) return null;
    final code = part['code'] as String? ?? '';
    return code.endsWith('_cancelled') ? 'ai_task_stopped' : code;
  }

  static const none = Thinking([], state: ThinkingState.working);

  final List<ThinkingPart> parts;
  final ThinkingState state;
  final int? seconds;

  bool get empty => parts.isEmpty;
  bool get working => state == ThinkingState.working;
  bool get stopped => state == ThinkingState.stopped;
  bool get thought => parts.any((part) => part is Thought);
  Iterable<ThinkingStep> get steps => parts.whereType<ThinkingStep>();

  Iterable<ThinkingStep> get chapters {
    final seen = <String>{};
    return steps.where(
      (step) =>
          step.chapter && step.state == LookState.done && seen.add(step.label),
    );
  }

  ThinkingStep? get lookedUp {
    final done = steps.where((step) => step.state == LookState.done);
    for (final tool in ['recap', 'search_book']) {
      if (done.where((step) => step.tool == tool).firstOrNull
          case final step?) {
        return step;
      }
    }
    return done.where((step) => step.tool != 'list_chapters').firstOrNull ??
        done.firstOrNull;
  }

  Thinking as(ThinkingState next) =>
      Thinking(parts, state: next, seconds: seconds);
}

int wholeSeconds(int milliseconds) {
  final seconds = (milliseconds + 500) ~/ 1000;
  return seconds < 1 ? 1 : seconds;
}

class ThinkingLog {
  final _parts = <ThinkingPart>[];
  int? _began, _ended;
  bool _gap = false, _missed = false;

  bool get missed => _missed;

  void thought(String delta, {required bool summary, required int at}) {
    if (delta.isEmpty) return;
    _began ??= at;
    final last = _parts.lastOrNull;
    if (last is Thought && last.summary == summary && !_gap) {
      _parts.last = Thought('${last.text}$delta', summary: summary);
    } else if (delta.trim().isNotEmpty) {
      _parts.add(Thought(delta, summary: summary));
      _gap = false;
    }
  }

  void step(Json call) {
    final at = _parts.indexWhere(
      (part) => part is ThinkingStep && part.id == call['callId'],
    );
    final before = at < 0 ? null : _parts[at] as ThinkingStep;
    final now = ThinkingStep.read(call, before: before);
    if (now == null) return;
    if (at < 0) {
      _parts.add(now);
    } else {
      _parts[at] = now;
    }
  }

  void answered(int at) {
    if (_began != null) _ended ??= at;
  }

  void interrupted() {
    _gap = _missed = true;
    for (final (i, part) in _parts.indexed) {
      if (part is ThinkingStep && part.running) _parts[i] = part.interrupted;
    }
  }

  Thinking read(ThinkingState state, {int? now}) {
    final began = _began, ended = _ended ?? now;
    return Thinking(
      List.unmodifiable(_parts),
      state: state,
      seconds: _missed || began == null || ended == null
          ? null
          : wholeSeconds(ended - began),
    );
  }
}

typedef ThinkingItem = ({String words, ThinkingStep? step});

class ThinkingPace {
  static const hold = 1300, lapse = 2600;
  static const ThinkingItem nothing = (words: '', step: null);

  ThinkingItem _shown = nothing, _wanted = nothing;
  int _since = 0;
  (String, int)? _over;

  ThinkingItem at(Thinking thinking, int now) {
    final newest = _newest(thinking);
    final step = newest.step;
    if (step == null || step.running) {
      _over = null;
    } else if (_over?.$1 != step.id) {
      _over = (step.id, now);
    }
    _wanted = switch (_over) {
      (_, final ended) when now - ended >= lapse => nothing,
      _ => newest,
    };
    if (_waits && (now - _since >= hold || _shown == nothing)) _since = now;
    if (!_waits || _since == now) _shown = _wanted;
    return _shown;
  }

  int? wait(int now) {
    if (_waits) return _since + hold - now;
    final (_, ended) = _over ?? ('', now - lapse);
    final left = ended + lapse - now;
    return left > 0 ? left : null;
  }

  bool get _waits =>
      _shown.step?.id != _wanted.step?.id || _shown.words != _wanted.words;

  static ThinkingItem _newest(Thinking thinking) =>
      switch (thinking.parts.lastOrNull) {
        null => nothing,
        final Thought thought => (words: thought.newest, step: null),
        final ThinkingStep step => (words: '', step: step),
      };
}
