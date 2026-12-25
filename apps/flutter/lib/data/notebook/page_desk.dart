import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../domain/notebook/journal.dart';
import '../../domain/notebook/kept_way.dart';
import '../../domain/notebook/note_page.dart';
import '../../domain/wire_values.dart' show Json;
import '../api.dart' show ApiFailure;
import 'page_store.dart';
import 'page_writer.dart';
import 'pages_remote.dart';

class PageDesk extends ChangeNotifier {
  PageDesk(this.remote, this.store, {this.calm, Stream<Json>? events}) {
    _events = events?.listen(_hear);
  }

  static const _most = 6;

  final PagesRemote remote;
  final PageStore store;
  final Duration? calm;
  StreamSubscription<Json>? _events;
  final _writers = <String, PageWriter>{};
  final _open = <PageWriter>{};
  Timer? _telling;
  bool _closed = false;
  Future<bool>? _greeted;
  NotebookHome? _home;
  KeptWay? _way;
  final _journals = <String, Journal>{};

  NotebookHome? get lastHome => _home;
  KeptWay? get lastWay => _way;
  Journal? lastJournal(String book) => _journals[book];
  bool get unsent => _writers.values.any((writer) => writer.unsent);

  Future<NotebookHome> home() async => _home = await remote.home();
  Future<Journal> journal(String book) async =>
      _journals[book] = await remote.journal(book);

  Future<KeptWay> way([Future<KeptWay> Function()? change]) async =>
      _way = await (change ?? remote.way)();

  Future<bool> greet() {
    if (_greeted != null) return Future.value(false);
    return _greeted = store.firstTime();
  }

  Future<void> resume() async {
    for (final id in await store.unsent()) {
      if (_closed) return;
      if (_writers.containsKey(id)) continue;
      unawaited(_writer(id).open());
    }
  }

  PageWriter _writer(String id) => _writers[id] ??= PageWriter(
    remote,
    store,
    id,
    calm: calm ?? const Duration(milliseconds: 700),
    saved: _tell,
    moved: (from, writer) {
      _writers.remove(from);
      _writers[writer.id] = writer;
    },
  );

  PageWriter open(String id) {
    final writer = _writers.remove(id) ?? _writer(id);
    _writers[id] = writer;
    _open.add(writer);
    unawaited(writer.open());
    return writer;
  }

  PageWriter fresh({String? book}) {
    final card = PageCard.fresh(
      freshId(),
      book: book,
      now: DateTime.now().millisecondsSinceEpoch,
    );
    final writer = _writer(card.id)..begin(card);
    _open.add(writer);
    return writer;
  }

  void close(PageWriter writer) {
    _open.remove(writer);
    if (writer.bare) {
      unawaited(_clear(writer));
    } else if (!writer.born && (writer.page?.empty ?? true)) {
      writer.discard();
    } else {
      writer.hold(null);
      unawaited(writer.flush());
    }
    _trim();
  }

  Future<void> _clear(PageWriter writer) async {
    await writer.refresh();
    if (_closed || _open.contains(writer) || !writer.bare) return;
    try {
      await delete(writer);
    } on ApiFailure catch (_) {}
  }

  Future<bool> reach(String page, String change, int revision) async {
    final writer = _writers[page];
    return writer != null &&
        _open.contains(writer) &&
        await writer.reach(revision, change);
  }

  void _trim() {
    final spare = [
      for (final writer in _writers.values)
        if (!_open.contains(writer) && !writer.unsent && !writer.busy) writer,
    ];
    final over = _writers.length - _most;
    for (final writer in spare) {
      final useless = !writer.born || writer.state != PageState.ready;
      if (!useless && spare.indexOf(writer) >= over) continue;
      _writers.remove(writer.id);
      writer.dispose();
    }
  }

  Future<void> flush() =>
      Future.wait([for (final writer in _writers.values) writer.flush()]);

  Future<String> delete(PageWriter writer) async {
    await writer.sent();
    final change = await remote.delete(writer.id);
    writer.discard();
    _tell();
    return change;
  }

  Future<UndoResult> undo(String change, {String? page}) async {
    try {
      final undone = await remote.undo(change, page: page);
      _tell();
      return undone.kept > 0 ? UndoResult.some : UndoResult.all;
    } on ApiFailure catch (error) {
      return error.status == 404 ? UndoResult.expired : UndoResult.unreachable;
    }
  }

  void _hear(Json event) {
    if (event['type'] == 'connected') {
      for (final writer in _writers.values) {
        if (writer.trouble == PageTrouble.waiting) writer.again();
      }
      return _tell();
    }
    if (event['type'] != 'notebook') return;
    final writer = _writers[event['page']];
    if (writer != null) {
      unawaited(
        writer.arrived(
          (event['revision'] as num?)?.toInt(),
          event['change'] as String?,
        ),
      );
    }
    _tell();
  }

  void _tell() {
    _telling?.cancel();
    if (_closed) return;
    _telling = Timer(const Duration(milliseconds: 300), notifyListeners);
  }

  @override
  void dispose() {
    _closed = true;
    _telling?.cancel();
    unawaited(_events?.cancel());
    for (final writer in _writers.values) {
      writer.dispose();
    }
    super.dispose();
  }
}
