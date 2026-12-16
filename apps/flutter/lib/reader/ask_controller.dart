import 'dart:async';
import 'package:flutter/material.dart';
import 'package:flutter/foundation.dart' show mapEquals;
import 'package:uuid/uuid.dart';
import '../data/api.dart';
import '../data/catalog.dart';
import '../data/conversations.dart';
import '../data/discovery.dart';
import 'components.dart';

class AskController extends ChangeNotifier {
  AskController(this.remote);
  final Conversations remote;
  final draft = TextEditingController();
  ChatModels? _catalog;
  ModelId? _picked;
  Model? get selected => _picked == null
      ? _catalog?.forThread(thread)
      : _catalog?.resolve(_picked, exact: true);
  int _refresh = 0;
  void catalog(ChatModels data) {
    if (_closed) return;
    _refresh++;
    _catalog = data;
    _publish();
  }

  Future<void> refreshModels() async {
    final version = ++_refresh;
    try {
      final result = await remote.models();
      if (version == _refresh) catalog(result);
    } catch (_) {
      // The menu offers an explicit retry. A missing catalog cannot authorize a send.
    }
  }

  Json? thread;
  String? error;
  CatalogBook? book;
  List<Json> messages = [];
  bool busy = false;
  bool get responding => thread?['liveTask'] != null;
  bool includeBook = true;
  void removeBook() {
    if (busy || remote.api.isDisplay) return;
    includeBook = false;
    _publish();
  }

  Json? get bookContext {
    final title = contextTitle;
    final id = thread?['book'] as String? ?? book?.id;
    if (!includeBook || title == null || id == null) return null;
    final recent = messages.reversed
        .expand((m) => items(m, 'context'))
        .where((c) => c['kind'] == 'book' && c['book'] == id)
        .firstOrNull;
    final chapter = book?.chapter ?? recent?['upToChapter'] as int?;
    final part = remote.api.isDisplay ? 'Ch.' : 'Chapter';
    final label = chapter == null ? title : '$title · up to $part $chapter';
    return {
      'kind': 'book',
      'book': id,
      'label': label,
      'upToChapter': ?chapter,
    };
  }

  String? get contextTitle => thread?['bookTitle'] as String? ?? book?.title;
  Timer? _poll;
  bool _closed = false;
  int _generation = 0;
  ({String id, String text, Model model, String op, Json? context})? _last;
  void _publish() {
    if (!_closed) notifyListeners();
  }

  @override
  void dispose() {
    _closed = true;
    _poll?.cancel();
    draft.dispose();
    super.dispose();
  }

  void reset([CatalogBook? target]) {
    if (busy) return;
    _generation++;
    _poll?.cancel();
    thread = null;
    _picked = null;
    messages = [];
    book = target;
    includeBook = true;
    draft.clear();
    _last = null;
    error = null;
    _publish();
  }

  Future<void> choose(Model model) async {
    if (_closed || busy || !model.enabled) return;
    if (thread == null) {
      _picked = model.id;
      _publish();
      return;
    }
    ++_generation;
    _poll?.cancel();
    busy = true;
    error = null;
    _publish();
    try {
      final next = await remote.change(
        thread!['id'] as String,
        model: model.id,
      );
      if (_closed) return;
      thread = next;
      _picked = null;
      _catalog?.defaults[next['mode'] as String? ?? 'ask'] = model.id;
    } catch (e) {
      error = humanError(e);
    } finally {
      busy = false;
      if (!_closed && responding) _schedule();
      _publish();
    }
  }

  void _schedule() {
    _poll?.cancel();
    final id = thread!['id'] as String;
    _poll = Timer(const Duration(seconds: 2), () => load(id, update: true));
  }

  void _apply(Json page) {
    thread = page['thread'] as Json;
    messages = items(page, 'messages');
    if (responding) _schedule();
  }

  Future<void> load(String id, {bool update = false}) async {
    if (busy || _closed) return;
    final current = ++_generation;
    _poll?.cancel();
    error = null;
    if (!update) {
      busy = true;
      _publish();
    }
    try {
      final page = await remote.load(id);
      if (_closed || current != _generation) return;
      if (!update) {
        draft.clear();
        book = null;
        includeBook = true;
        _last = null;
        _picked = null;
      }
      _apply(page);
    } catch (e) {
      if (current == _generation) error = humanError(e);
    } finally {
      if (current == _generation) {
        busy = false;
        _publish();
      }
    }
  }

  Future<void> send({required Future<bool> Function() consent}) async {
    final model = selected;
    final prompt = draft.text.trim();
    if (busy ||
        responding ||
        prompt.length < 2 ||
        model == null ||
        !model.enabled) {
      return;
    }
    busy = true;
    error = null;
    _publish();
    try {
      if (model.free && !await consent()) return;
      if (_closed || draft.text.trim() != prompt || selected?.id != model.id) {
        return;
      }
      thread ??= await remote.create(book?.id, model);
      _catalog?.defaults[thread?['mode'] as String? ?? 'ask'] = model.id;
      if (_closed) return;
      final id = thread!['id'] as String;
      final attachment = bookContext;
      final old = _last;
      final same =
          old != null &&
          old.id == id &&
          old.text == prompt &&
          old.model.id == model.id &&
          mapEquals(old.context, attachment);
      final op = same ? old.op : const Uuid().v4();
      _last = (id: id, text: prompt, model: model, op: op, context: attachment);
      await remote.send(id, prompt, op, model, [?attachment]);
      if (_closed) return;
      _last = null;
      draft.clear();
      final page = await remote.load(id);
      if (!_closed) _apply(page);
    } catch (e) {
      error = humanError(e);
    } finally {
      busy = false;
      _publish();
    }
  }

  Future<void> stop() async {
    if (!responding || busy) return;
    _poll?.cancel();
    _generation++;
    busy = true;
    _publish();
    try {
      thread = await remote.stop(thread!['id'] as String);
    } catch (e) {
      error = humanError(e);
    } finally {
      busy = false;
      _publish();
    }
  }
}
