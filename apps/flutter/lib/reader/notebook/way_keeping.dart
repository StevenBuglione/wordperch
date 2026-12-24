import 'dart:async';

import '../../data/api.dart';
import '../../data/notebook/page_writer.dart' show UndoResult, freshId;
import '../../domain/notebook/kept_way.dart';
import '../../domain/notebook_visuals/note_sheet.dart';
import 'one_task.dart';

enum WayTrouble { unsaved, full, unshown }

typedef _Kept = ({SheetLayout? layout, String? change, bool rule});

class WayKeeping extends OneTask {
  WayKeeping(super.session) {
    session.pages.addListener(_stale);
  }
  SheetLayout? _trying;
  String? _fresh;
  _Kept? _kept;
  bool unread = false;

  KeptWay? get way => session.pages.lastWay;
  KeptTrial? get trial {
    final now = way?.trial;
    if (now == null || now.rule != null) return now;
    return _trying == null || _trying == now.layout ? now : null;
  }

  SheetLayout? get trying => _trying ?? trial?.layout;
  KeptRule? get fresh => way?.rule(_fresh);
  bool get changed => _kept != null;
  bool get followed => _kept?.rule ?? false;

  Future<void> look() async {
    final was = way;
    try {
      final now = await session.pages.way();
      unread = false;
      if (was != null) _fresh = now.cameAfter(was)?.id ?? _fresh;
    } on ApiFailure catch (_) {
      unread = true;
    }
    tell();
  }

  void _stale() => unawaited(look());

  Future<WayTrouble?> _write(Future<KeptWay> Function() change) async {
    try {
      await session.pages.way(change);
      return null;
    } on ApiFailure catch (error) {
      return error.code == 'notebook_rules_full'
          ? WayTrouble.full
          : WayTrouble.unsaved;
    } finally {
      tell();
    }
  }

  Future<WayTrouble?> choose(SheetLayout layout) async {
    _trying = layout;
    _kept = null;
    _fresh = null;
    tell();
    if (running) return null;
    var wanted = _wanted;
    while (wanted != null) {
      final page = way!.page!.id, asked = wanted;
      final shown = await run(
        (operation) =>
            session.pages.remote.tryWay(page, operation, layout: asked),
      );
      if (closed) return null;
      if (!shown) return WayTrouble.unshown;
      await look();
      final next = _wanted;
      if (next == wanted) break;
      wanted = next;
    }
    return null;
  }

  SheetLayout? get _wanted {
    final now = way, next = _trying;
    if (now == null || next == null || next == now.layout) return null;
    return now.lacks(next) && now.trial?.layout != next ? next : null;
  }

  Future<WayTrouble?> show(String rule) async {
    final page = way?.page?.id;
    if (page == null || running) return null;
    _trying = null;
    _kept = null;
    final shown = await run(
      (operation) => session.pages.remote.tryWay(page, operation, rule: rule),
    );
    if (closed) return null;
    if (!shown) return WayTrouble.unshown;
    await look();
    return null;
  }

  Future<WayTrouble?> keep() async {
    final now = way, trial = this.trial, layout = trying;
    if (now == null) return null;
    final remote = session.pages.remote;
    String? change;
    final trouble = await _write(() async {
      if (trial == null) return remote.chooseLayout(layout ?? now.layout);
      final kept = await remote.keepTrial();
      change = kept.change;
      return kept.way;
    });
    if (trouble != null) return trouble;
    final rule = trial?.rule != null;
    _kept = (layout: rule ? null : now.layout, change: change, rule: rule);
    _trying = _fresh = null;
    tell();
    return null;
  }

  Future<WayTrouble?> leave() async {
    _trying = _fresh = null;
    tell();
    if (way?.trial == null) return null;
    return _write(session.pages.remote.leaveTrial);
  }

  Future<UndoResult> undo() async {
    final kept = _kept;
    if (kept == null) return UndoResult.nothing;
    var result = UndoResult.all;
    if (kept.layout case final before?) {
      final trouble = await _write(
        () => session.pages.remote.chooseLayout(before),
      );
      if (trouble != null) return UndoResult.unreachable;
    }
    if (kept.change case final change?) {
      result = await session.pages.undo(change);
    }
    if (result != UndoResult.unreachable) _kept = null;
    tell();
    return result;
  }

  Future<WayTrouble?> add(String words, String? book) async {
    final id = freshId();
    _kept = null;
    final trouble = await _write(
      () => session.pages.remote.addRule((id: id, words: words, book: book)),
    );
    if (trouble == null) _fresh = id;
    tell();
    return trouble;
  }

  Future<WayTrouble?> change(String rule, String words, String? book) async {
    final trouble = await _write(
      () =>
          session.pages.remote.changeRule((id: rule, words: words, book: book)),
    );
    if (trouble == null) _fresh = rule;
    tell();
    return trouble;
  }

  Future<WayTrouble?> remove(String rule) =>
      _write(() => session.pages.remote.removeRule(rule));

  @override
  void dispose() {
    session.pages.removeListener(_stale);
    super.dispose();
  }
}
