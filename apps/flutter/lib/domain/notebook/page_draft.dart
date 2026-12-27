import '../wire_values.dart' show Json;
import 'block.dart';
import 'note_page.dart';
import 'steps.dart';

class PageBatch {
  const PageBatch(this.id, this.revision, this.steps, this.body);
  final String id;
  final int revision;
  final List<PageStep> steps;
  final Json body;

  static PageBatch? fromJson(Object? json) => switch (json) {
    {
      'id': final String id,
      'revision': final int revision,
      'steps': final List<Object?> steps,
      'body': final Json body,
    } =>
      PageBatch(id, revision, readSteps(steps), body),
    _ => null,
  };

  Json toJson() => {
    'id': id,
    'revision': revision,
    'steps': [for (final step in steps) step.toJson()],
    'body': body,
  };
}

List<PageStep> readSteps(Object? rows) => [
  if (rows is List)
    for (final row in rows)
      if (row is Json) ?PageStep.fromJson(row),
];

enum Undone { nothing, all, some }

class PageDraft {
  PageDraft(this._base, this._fresh) : _page = _base;

  factory PageDraft.restore(
    NotePage base,
    Json saved,
    String Function() fresh,
  ) {
    final draft = PageDraft(base, fresh)
      .._flying = PageBatch.fromJson(saved['flying'])
      .._pending = readSteps(saved['pending']);
    return draft
      .._reconcile()
      .._draw();
  }

  static const pause = Duration(milliseconds: 1600);
  static const depth = 200, most = 200;

  final String Function() _fresh;
  NotePage _base, _page;
  PageBatch? _flying;
  List<PageStep> _pending = [];
  final _back = <List<PageStep>>[];
  final _forward = <List<PageStep>>[];
  String? _typing, _held;
  DateTime? _typed;

  NotePage get base => _base;
  NotePage get page => _page;
  PageBatch? get flying => _flying;
  List<PageStep> get pending => List.unmodifiable(_pending);
  bool get unsent => _flying != null || _pending.isNotEmpty;
  bool get canUndo => _back.isNotEmpty;
  bool get canRedo => _forward.isNotEmpty;
  String? get held => _held;

  Json toJson() => {
    'flying': ?_flying?.toJson(),
    'pending': [for (final step in _pending) step.toJson()],
  };

  void act(List<PageStep> steps, {bool quiet = false}) {
    final back = undoing(_page, steps);
    if (back.isEmpty) return;
    _typing = null;
    if (!quiet) _remember(back);
    _add(steps);
  }

  void write(PageBlock block, DateTime now) {
    final before = _page.block(block.id);
    if (before == null || before == block) return;
    final last = _back.lastOrNull;
    final goesOn =
        _typing == block.id &&
        _typed != null &&
        now.difference(_typed!) < pause &&
        last != null &&
        last.length == 1;
    if (goesOn && last.single is ChangeBlock) {
      _back.last = [ChangeBlock((last.single as ChangeBlock).changed, block)];
      _forward.clear();
    } else {
      _remember([ChangeBlock(before, block)]);
    }
    _typing = block.id;
    _typed = now;
    _add([ChangeBlock(block, before)]);
  }

  void rename(String title, DateTime now) {
    if (title == _page.title) return;
    final goesOn =
        _typing == '' && _typed != null && now.difference(_typed!) < pause;
    if (!goesOn) _remember([TitlePage(_page.title)]);
    _typing = '';
    _typed = now;
    _add([TitlePage(title)]);
  }

  Undone undo() => _turn(_back, _forward);
  Undone redo() => _turn(_forward, _back);

  Undone _turn(List<List<PageStep>> from, List<List<PageStep>> to) {
    _typing = null;
    while (from.isNotEmpty && undoing(_page, from.last).isEmpty) {
      from.removeLast();
    }
    if (from.isEmpty) return Undone.nothing;
    final steps = from.removeLast();
    final held = _held;
    _held = null;
    final kept = [
      for (final step in steps)
        if (!_since(step)) step,
    ];
    final opposite = undoing(_page, kept);
    if (opposite.isNotEmpty) to.add(opposite);
    _add(kept);
    _held = held != null && _page.at(held) >= 0 ? held : null;
    return kept.length == steps.length
        ? Undone.all
        : kept.isEmpty
        ? Undone.nothing
        : Undone.some;
  }

  bool _since(PageStep step) => switch (step) {
    ChangeBlock(:final was, :final changed) => switch (_page.block(
      changed.id,
    )) {
      final now? => !now.says(was),
      null => true,
    },
    _ => false,
  };

  void _remember(List<PageStep> back) {
    _forward.clear();
    _back.add(back);
    if (_back.length > depth) _back.removeAt(0);
  }

  void _add(List<PageStep> steps) {
    for (final step in steps) {
      _pending = tightened(_pending, step);
    }
    _page = replay(_page, steps);
    if (_held case final held? when steps.any((s) => s.block == held)) {
      _reconcile();
      _draw();
    }
  }

  void hold(String? id) {
    if (_held == id) return;
    _held = id;
    _typing = null;
    _draw();
  }

  PageBatch? take(String operation) {
    if (_flying != null) return _flying;
    if (_pending.isEmpty) return null;
    final steps = _pending.take(most).toList();
    _pending = _pending.skip(most).toList();
    return _flying = PageBatch(operation, _base.revision, steps, {
      'operationId': operation,
      'revision': _base.revision,
      'operations': operations(_base, steps),
    });
  }

  bool landed(PageCard card, List<PageBlock> touched) {
    final batch = _flying;
    if (batch == null || card.revision != batch.revision + 1) return false;
    if (_base.revision != batch.revision) return false;
    final now = replay(_base, batch.steps);
    final fresh = {for (final block in touched) block.id: block};
    _flying = null;
    receive(
      now.copy(
        card: card,
        blocks: [for (final block in now.blocks) fresh[block.id] ?? block],
      ),
    );
    return true;
  }

  void settled(NotePage saved) {
    _flying = null;
    receive(saved);
  }

  void refused() {
    final batch = _flying;
    if (batch == null) return;
    _flying = null;
    var steps = batch.steps;
    for (final step in _pending) {
      steps = tightened(steps, step);
    }
    _pending = [...steps];
  }

  bool refusedKind() {
    refused();
    final kept = [
      for (final step in _pending)
        if (step is! KindPage) step,
    ];
    if (kept.length == _pending.length) return false;
    _pending = kept;
    _draw();
    return true;
  }

  void drop() {
    _flying = null;
    _pending = [];
    _back.clear();
    _forward.clear();
    _draw();
  }

  void receive(NotePage next) {
    if (next.revision < _base.revision) return;
    _base = next;
    if (_flying == null) _reconcile();
    _draw();
  }

  void _reconcile() {
    if (_flying != null) return;
    final next = <PageStep>[];
    for (final step in _pending) {
      if (step is! ChangeBlock) {
        next.add(step);
        continue;
      }
      final mine = step.changed;
      if (next.any((s) => s is InsertBlock && s.block == mine.id)) {
        next.add(step);
        continue;
      }
      final theirs = _base.block(mine.id);
      if (theirs == null) {
        final at = _page.at(mine.id);
        next.add(InsertBlock(mine.copy(byAgent: false), spotOf(_page, at)));
        continue;
      }
      final apart = !theirs.says(step.was) && !theirs.says(mine);
      next.add(ChangeBlock(mine, theirs));
      if (apart && !theirs.byAgent && theirs.text.trim().isNotEmpty) {
        next.add(
          InsertBlock(theirs.copy(id: _fresh()), (
            after: mine.id,
            near: _base.at(mine.id) + 1,
          )),
        );
      }
    }
    _pending = next;
  }

  void _draw() {
    final last = _page;
    var next = replay(_base, [...?_flying?.steps, ..._pending]);
    final held = _held;
    final mine = held == null ? null : last.block(held);
    if (mine != null) {
      final at = next.at(mine.id);
      if (at < 0) {
        next = InsertBlock(mine, spotOf(last, last.at(mine.id))).on(next);
      } else if (!next.blocks[at].says(mine)) {
        next = next.copy(blocks: [...next.blocks]..[at] = mine);
      }
    }
    _page = next;
  }
}
