import 'dart:async';
import 'package:flutter/material.dart';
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
  Model? selected;
  Json? thread;
  String? error;
  CatalogBook? book;
  List<Json> messages = [];
  bool busy = false;
  bool get responding => thread?['liveTask'] != null;
  String? get contextTitle => thread?['bookTitle'] as String? ?? book?.title;
  Timer? _poll;
  bool _closed = false;
  int _generation = 0;
  ({String id, String text, Model model, String op})? _last;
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
    messages = [];
    book = target;
    draft.clear();
    _last = null;
    error = null;
    _publish();
  }

  void choose(Model model) {
    selected = model;
    _publish();
  }

  void _apply(Json page) {
    thread = page['thread'] as Json;
    messages = items(page, 'messages');
    if (responding) {
      _poll = Timer(
        const Duration(seconds: 2),
        () => load(thread!['id'] as String, update: true),
      );
    }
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
        _last = null;
        selected = null;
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

  Future<void> send() async {
    final model = selected;
    final prompt = draft.text.trim();
    if (busy || responding || prompt.isEmpty || model == null) return;
    busy = true;
    error = null;
    _publish();
    try {
      thread ??= await remote.create(book?.id, model);
      if (_closed) return;
      final id = thread!['id'] as String;
      final old = _last;
      final same =
          old != null &&
          old.id == id &&
          old.text == prompt &&
          old.model == model;
      final op = same ? old.op : const Uuid().v4();
      _last = (id: id, text: prompt, model: model, op: op);
      await remote.send(id, prompt, op, model);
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
