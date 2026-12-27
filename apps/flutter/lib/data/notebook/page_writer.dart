import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:uuid/uuid.dart';

import '../../domain/notebook/block.dart';
import '../../domain/notebook/note_page.dart';
import '../../domain/notebook/page_draft.dart';
import '../../domain/notebook/steps.dart';
import '../api.dart';
import 'page_store.dart';
import 'pages_remote.dart';

enum PageState { loading, unread, gone, ready }

enum PageTrouble { waiting, full, crowded, refused, unkept }

enum UndoResult { nothing, all, some, expired, unreachable }

String freshId() => const Uuid().v4();

class PageWriter extends ChangeNotifier {
  PageWriter(
    this.remote,
    this.store,
    this._id, {
    this.calm = const Duration(milliseconds: 700),
    this.saved,
    this.moved,
  });

  final PagesRemote remote;
  final PageStore store;
  final Duration calm;
  final void Function()? saved;
  final void Function(String from, PageWriter writer)? moved;
  String _id;
  PageDraft? _draft;
  PageState state = PageState.loading;
  PageTrouble? _trouble;
  bool _born = true, _closed = false, _busy = false, _again = false;
  bool _unkept = false;
  int _delay = 2;
  Timer? _next;
  NotePage? _keptBase;
  bool _stored = false;
  Future<void>? _keeping, _sending;
  bool _dirty = false;
  String? _arrived;
  int _arrivals = 0, _awaited = 0;
  Future<void>? _arriving;
  bool _bare = false;
  final _mine = <String>{}, _passed = <String>[];
  List<PastChange> _earlier = const [];

  String get id => _id;
  NotePage? get page => _draft?.page;
  PageTrouble? get trouble => _unkept && unsent ? PageTrouble.unkept : _trouble;
  bool get born => _born;
  bool get unsent => _draft?.unsent ?? false;
  bool get busy => _busy || _keeping != null;
  int get arrivals => _arrivals;
  bool get bare => _bare && _born && !unsent && (page?.empty ?? true);
  bool get canUndo =>
      _arrived != null ||
      (_draft?.canUndo ?? false) ||
      _passed.isNotEmpty ||
      _earlier.isNotEmpty;
  bool get canRedo => _draft?.canRedo ?? false;

  void begin(PageCard card) {
    _born = false;
    _draft = PageDraft(NotePage(card: card), freshId);
    state = PageState.ready;
  }

  Future<void> open() async {
    if (_draft == null) {
      final kept = await store.read(_id);
      if (_closed) return;
      if (kept != null && _draft == null) {
        _born = kept.born;
        _draft = PageDraft.restore(kept.base, kept.steps, freshId);
        _keptBase = kept.base;
        _stored = true;
        state = PageState.ready;
        notifyListeners();
      }
    }
    if (_born) await refresh();
    unawaited(_look());
    _pump();
  }

  Future<void> refresh({bool arrives = false}) async {
    try {
      final page = await remote.read(_id);
      if (_closed) return;
      final draft = _draft;
      if (draft == null) {
        _draft = PageDraft(page, freshId);
      } else {
        draft.receive(page);
      }
      state = PageState.ready;
      if (arrives) _arrivals++;
    } on ApiFailure catch (error) {
      if (_closed) return;
      if (error.status == 404) {
        if (unsent) return _pump();
        state = PageState.gone;
      } else if (_draft == null) {
        state = PageState.unread;
      }
    }
    notifyListeners();
  }

  Future<void> _look() async {
    if (!_born) return;
    try {
      final past = await remote.history(_id);
      if (_closed) return;
      _earlier = [
        for (final change in past)
          if (!change.undone &&
              !change.madePage &&
              !_mine.contains(change.id) &&
              !_passed.contains(change.id) &&
              change.id != _arrived)
            change,
      ];
      notifyListeners();
    } on ApiFailure catch (_) {}
  }

  Future<void> arrived(int? revision, String? change) async {
    if (_draft == null || !_born) return;
    if (change != null && _mine.contains(change)) return;
    if (revision != null && revision <= _draft!.base.revision) return;
    if (change != null && change != _arrived) {
      _pass();
      _arrived = change;
    }
    if (_busy) {
      _again = true;
      return;
    }
    final coming = _arriving;
    if (coming != null && revision != null && revision <= _awaited) {
      return coming;
    }
    _awaited = revision ?? _awaited;
    final next = _arriving = refresh(arrives: true);
    await next;
    if (identical(_arriving, next)) _arriving = null;
  }

  Future<bool> reach(int revision, String? change) async {
    for (var tries = 0; tries < 4 && !_closed; tries++) {
      if ((_draft?.base.revision ?? 0) >= revision) return true;
      if (_busy) {
        await _sending;
      } else {
        await arrived(revision, change);
      }
    }
    return !_closed && (_draft?.base.revision ?? 0) >= revision;
  }

  Future<bool> bear() async {
    if (_busy) await _sending;
    final draft = _draft;
    if (draft == null || _closed) return false;
    if (!_born) {
      _next?.cancel();
      _bare = true;
      _busy = true;
      final bearing = _bear(draft).whenComplete(() => _busy = false);
      _sending = bearing.catchError((Object _) {});
      try {
        await bearing;
      } on ApiFailure catch (_) {
        return false;
      }
    }
    await sent();
    return _born && !_closed;
  }

  void _pass() {
    if (_arrived case final change?) _passed.add(change);
    _arrived = null;
  }

  void _changed() {
    _pass();
    notifyListeners();
    unawaited(_keep());
    _later(calm);
  }

  void act(List<PageStep> steps, {bool quiet = false}) {
    final draft = _draft;
    if (draft == null || steps.isEmpty) return;
    draft.act(steps, quiet: quiet);
    _changed();
  }

  void write(PageBlock block) {
    _draft?.write(block, DateTime.now());
    _changed();
  }

  void rename(String title) {
    _draft?.rename(title, DateTime.now());
    _changed();
  }

  void hold(String? id) {
    final draft = _draft;
    if (draft == null || draft.held == id) return;
    draft.hold(id);
    notifyListeners();
  }

  Future<UndoResult> undo() async {
    final draft = _draft;
    if (draft == null) return UndoResult.nothing;
    final arrived = _arrived;
    if (arrived == null && draft.canUndo) {
      final done = draft.undo();
      _changed();
      return switch (done) {
        Undone.all => UndoResult.all,
        Undone.some => UndoResult.some,
        Undone.nothing => UndoResult.nothing,
      };
    }
    final change = arrived ?? _passed.lastOrNull ?? _earlier.firstOrNull?.id;
    if (change == null) return UndoResult.nothing;
    try {
      final undone = await remote.undo(change);
      if (_closed) return UndoResult.all;
      _mine.add(change);
      if (_arrived == change) _arrived = null;
      _passed.remove(change);
      _earlier = [
        for (final past in _earlier)
          if (past.id != change) past,
      ];
      await refresh();
      saved?.call();
      return undone.kept > 0 ? UndoResult.some : UndoResult.all;
    } on ApiFailure catch (error) {
      if (!error.unavailable) {
        _arrived = null;
        _passed.remove(change);
        _earlier = [
          for (final past in _earlier)
            if (past.id != change) past,
        ];
        notifyListeners();
      }
      return error.status == 404 ? UndoResult.expired : UndoResult.unreachable;
    }
  }

  void redo() {
    if (_draft?.redo() == Undone.nothing) return;
    _changed();
  }

  Future<void> flush() async {
    await _keep();
    _next?.cancel();
    _pump();
  }

  Future<void> sent() async {
    await flush();
    await _sending;
  }

  void again() {
    _trouble = null;
    _delay = 2;
    notifyListeners();
    _pump();
  }

  void discard() {
    _next?.cancel();
    _draft?.drop();
    unawaited(_keep());
    notifyListeners();
  }

  Future<void> _keep() {
    _dirty = true;
    return _keeping ??= _drain().whenComplete(() {
      _keeping = null;
      if (!_closed && !unsent) saved?.call();
    });
  }

  Future<void> _drain() async {
    while (_dirty) {
      _dirty = false;
      final draft = _draft;
      if (draft == null) return;
      final base = draft.base;
      final done = draft.unsent
          ? await store.keep(
              _id,
              base: identical(base, _keptBase) ? null : base,
              steps: {...draft.toJson(), if (!_born) 'born': false},
            )
          : !_stored || await store.clear(_id);
      if (done) {
        _stored = draft.unsent;
        _keptBase = _stored ? base : null;
      }
      if (_unkept == done) {
        _unkept = !done;
        if (!_closed) notifyListeners();
      }
    }
  }

  void _say(PageTrouble? next) {
    if (_closed || _trouble == next) return;
    _trouble = next;
    notifyListeners();
  }

  void _later(Duration wait) {
    _next?.cancel();
    if (!_closed) _next = Timer(wait, _pump);
  }

  void _pump() {
    if (_busy || _closed || !unsent) return;
    if (!_born && _draft!.page.empty) return;
    _busy = true;
    unawaited(
      _sending = _send().whenComplete(() {
        _busy = false;
        if (_closed) return;
        if (_again) {
          _again = false;
          unawaited(refresh(arrives: true));
        }
        if (!unsent) saved?.call();
      }),
    );
  }

  Future<void> _send() async {
    var clashes = 0;
    while (unsent && !_closed) {
      final draft = _draft!;
      try {
        if (!_born) await _bear(draft);
        final batch = draft.take(freshId());
        if (batch == null) break;
        await _keep();
        final done = await remote.edit(_id, batch.body);
        _mine.add(done.change);
        if (!draft.landed(done.card, done.blocks)) {
          draft.settled(await remote.read(_id));
        }
        _delay = 2;
        await _keep();
        _trouble = null;
        if (!_closed) notifyListeners();
      } on ApiFailure catch (error) {
        if (_closed) return;
        if (error.code == 'book_not_found') return _wait();
        if (error.status == 404) {
          await _rebear(draft);
          continue;
        }
        if (error.status == 409 && !error.code.endsWith('_full')) {
          if (++clashes > 6) return _wait();
          draft.refused();
          try {
            draft.receive(await remote.read(_id));
          } on ApiFailure catch (again) {
            if (again.status == 404) {
              await _rebear(draft);
              continue;
            }
            return _wait();
          }
          await _keep();
          notifyListeners();
          continue;
        }
        if (error.status == 400 && draft.refusedKind()) {
          _trouble = null;
          await _keep();
          if (!_closed) notifyListeners();
          continue;
        }
        if (const {400, 409, 413, 422}.contains(error.status)) {
          draft.refused();
          await _keep();
          return _say(switch (error.code) {
            'notebook_full' => PageTrouble.crowded,
            'notebook_page_full' => PageTrouble.full,
            _ => PageTrouble.refused,
          });
        }
        return _wait();
      }
    }
  }

  void _wait() {
    _say(PageTrouble.waiting);
    _later(Duration(seconds: _delay));
    _delay = (_delay * 2).clamp(2, 60);
  }

  Future<void> removePair(String pair) async {
    await remote.removePair(pair);
    final draft = _draft;
    if (draft == null || _closed) return;
    draft.receive(
      draft.base.copy(
        pairs: [
          for (final kept in draft.base.pairs)
            if (kept.id != pair) kept,
        ],
      ),
    );
    await _keep();
    if (!_closed) notifyListeners();
  }

  Future<void> _bear(PageDraft draft) async {
    final made = await remote.create(draft.base.card, _id);
    _mine.add(made.change);
    _born = true;
    draft.receive(NotePage(card: made.card, blocks: made.blocks));
    await _keep();
  }

  Future<void> _rebear(PageDraft draft) async {
    final now = draft.page;
    final from = _id;
    await store.clear(from);
    _id = freshId();
    _born = _stored = false;
    _keptBase = null;
    _earlier = const [];
    _passed.clear();
    final held = draft.held;
    final card = PageCard.fresh(
      _id,
      book: now.card.book,
      kind: switch (now.card.kind) {
        PageKind.book => PageKind.page,
        final kind => kind,
      },
      now: DateTime.now().millisecondsSinceEpoch,
    );
    final blocks = now.blocks;
    _draft = PageDraft(NotePage(card: card), freshId)
      ..act([
        if (now.title.isNotEmpty) TitlePage(now.title),
        for (final (i, block) in blocks.indexed)
          InsertBlock(block, (
            after: i == 0 ? null : blocks[i - 1].id,
            near: i,
          )),
      ])
      ..hold(held);
    moved?.call(from, this);
    await _keep();
    if (!_closed) notifyListeners();
  }

  @override
  void dispose() {
    _closed = true;
    _next?.cancel();
    super.dispose();
  }
}
