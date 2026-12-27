import 'dart:async';

import 'package:collection/collection.dart';
import 'package:flutter/foundation.dart' show mapEquals;
import 'package:material_ui/material_ui.dart';
import 'package:uuid/uuid.dart';

import '../data/api.dart';
import '../data/catalog.dart';
import '../data/conversations.dart';
import '../data/discovery.dart';
import '../data/task_feed.dart';
import '../domain/ai_problems.dart';
import '../domain/reading_question.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'intelligence/problem_words.dart';

typedef _Asked = ({
  String id,
  String text,
  Model model,
  String op,
  Json? context,
  Json? selection,
  List<Json> extra,
});

class AskMoment {
  const AskMoment._(
    this.thread,
    this._messages,
    this.book,
    this._picked,
    this._last,
    this.draft, {
    required this.includeBook,
  });
  final Json? thread;
  final List<Json> _messages;
  final CatalogBook? book;
  final bool includeBook;
  final ModelId? _picked;
  final _Asked? _last;
  final TextEditingValue draft;

  AskMoment holding(TextEditingValue draft) => AskMoment._(
    thread,
    _messages,
    book,
    _picked,
    _last,
    draft,
    includeBook: includeBook,
  );
}

class AskController extends ChangeNotifier {
  AskController(this.remote, {this.feed, this.origin}) {
    _events = feed?.conversation.listen(_event);
  }
  final TaskFeed? feed;
  final ReadingQuestion? origin;
  String get mode =>
      thread?['mode'] as String? ??
      (includeBook ? origin?.mode : null) ??
      'ask';

  Json? get selection {
    final target = book;
    if (!includeBook ||
        target == null ||
        messages.isNotEmpty ||
        remote.api.isDisplay ||
        (thread?['book'] != null && thread?['book'] != target.id)) {
      return null;
    }
    return origin?.selection(target.id);
  }

  StreamSubscription<Json>? _events;
  String? _opening;
  int _changes = 0;
  Json? _newThread;

  void _event(Json e) {
    if (_closed) return;
    final id = thread?['id'] ?? _opening;
    if (id == null) return;
    if (e['type'] == 'connected') {
      if (!busy && thread != null) unawaited(load(id as String, update: true));
      return;
    }
    if (e['type'] == 'thread') {
      final patch = e['thread'] as Json;
      if (patch['id'] != id) return;
      _changes++;
      _newThread = patch;
      if (thread != null) {
        thread = patch;
        _poll?.cancel();
        if (responding) _schedule();
      }
    } else if (e['type'] == 'message') {
      final row = e['message'] as Json;
      if (row['thread'] != id || row['id'] == null) return;
      if (!messages.any((m) => m['id'] == row['id'])) _merge([row]);
    } else {
      return;
    }
    _publish();
  }

  void _merge(List<Json> page) {
    final ids = page.map((v) => v['id']).toSet();
    final extra = messages.where((v) => !ids.contains(v['id'])).toList();
    if (page.length == 1 &&
        messages.isNotEmpty &&
        extra.length == messages.length) {
      messages = [...messages, ...page];
    } else {
      messages = [...page, ...extra];
    }
    if (extra.isNotEmpty) {
      final indexed = messages.indexed.toList()
        ..sort((a, b) {
          final at = (a.$2['createdAt'] as int? ?? 0).compareTo(
            b.$2['createdAt'] as int? ?? 0,
          );
          return at == 0 ? a.$1.compareTo(b.$1) : at;
        });
      messages = indexed.map((i) => i.$2).toList();
    }
  }

  final Conversations remote;
  final draft = TextEditingController();
  ChatModels? _catalog;
  ChatModels? get models => _catalog;
  ModelId? _picked;
  Model? get selected => _picked == null
      ? _catalog?.forThread(thread, mode: mode)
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
    } on Object catch (_) {}
  }

  Json? thread;
  Retold? errorSaid;
  String? get error => errorSaid?.call(shownWords);
  CatalogBook? book;
  String? project;
  List<Json> messages = [];
  bool busy = false;
  bool get responding => thread?['liveTask'] != null;
  bool includeBook = true;
  void selectBook(CatalogBook? next) {
    if (busy || thread != null || origin != null || _closed) return;
    book = next;
    includeBook = true;
    _last = null;
    _publish();
  }

  void removeBook() {
    if (busy || remote.api.isDisplay) return;
    if (thread == null && origin == null) {
      selectBook(null);
      return;
    }
    includeBook = false;
    _publish();
  }

  void restoreBook() {
    if (busy || remote.api.isDisplay || contextTitle == null || _closed) return;
    includeBook = true;
    _publish();
  }

  bool behind = false;

  ({String book, int? chapter})? _reached;

  void reached(String book, int? chapter) {
    final next = (book: book, chapter: chapter);
    if (_reached == next) return;
    _reached = next;
    _publish();
  }

  void readingBehind(bool value) {
    if (behind == value) return;
    behind = value;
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
    final reached = _reached;
    final chapter = origin != null
        ? origin!.chapter
        : reached != null && reached.book == id
        ? reached.chapter
        : book?.chapter ?? recent?['upToChapter'] as int?;
    final scope = remote.api.isDisplay
        ? shownWords.aiBookScopeTv
        : shownWords.aiBookScope;
    final label = chapter == null || behind ? title : scope(title, chapter);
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
  _Asked? _last;
  void _publish() {
    if (!_closed) notifyListeners();
  }

  @override
  void dispose() {
    _closed = true;
    unawaited(_events?.cancel());
    _poll?.cancel();
    draft.dispose();
    super.dispose();
  }

  AskMoment get moment => AskMoment._(
    thread,
    messages,
    book,
    _picked,
    _last,
    draft.value,
    includeBook: includeBook,
  );

  void resume(AskMoment saved) {
    if (busy || _closed) return;
    _generation++;
    _poll?.cancel();
    _newThread = null;
    thread = saved.thread;
    _opening = thread?['id'] as String?;
    messages = saved._messages;
    book = saved.book;
    includeBook = saved.includeBook;
    _picked = saved._picked;
    _last = saved._last;
    errorSaid = null;
    draft.value = saved.draft;
    _publish();
    if (_opening case final id?) unawaited(load(id, update: true));
  }

  ModelId? get picked => _picked;

  void pick(ModelId? model) {
    if (busy || thread != null || _closed) return;
    _picked = model;
    _publish();
  }

  void reset([CatalogBook? target]) {
    if (busy) return;
    _generation++;
    _poll?.cancel();
    _opening = null;
    _newThread = null;
    thread = null;
    _picked = null;
    messages = [];
    book = target;
    includeBook = true;
    draft.clear();
    _last = null;
    errorSaid = null;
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
    errorSaid = null;
    _publish();
    try {
      final next = await remote.change(
        thread!['id'] as String,
        model: model.id,
      );
      if (_closed) return;
      thread = next;
      _picked = null;
      _catalog?.use(model.id);
    } on Object catch (e) {
      errorSaid = (_) => humanError(e);
    } finally {
      busy = false;
      if (!_closed && responding) _schedule();
      _publish();
    }
  }

  void _schedule() {
    _poll?.cancel();
    final id = thread!['id'] as String;
    _poll = Timer(
      Duration(seconds: feed?.connected == true ? 15 : 2),
      () => load(id, update: true),
    );
  }

  void _apply(Json page, int version) {
    thread = version != _changes && _newThread != null
        ? _newThread
        : page['thread'] as Json;
    _merge(items(page, 'messages'));
    if (responding) _schedule();
  }

  Future<void> load(
    String id, {
    bool update = false,
    bool keepDraft = false,
  }) async {
    if (busy || _closed) return;
    final current = ++_generation;
    final version = _changes;
    if (!update) _opening = id;
    if (thread != null && thread!['id'] != id) {
      thread = _newThread = null;
      messages = [];
    }
    _poll?.cancel();
    errorSaid = null;
    if (!update) {
      busy = true;
      _publish();
    }
    try {
      final page = await remote.load(id);
      if (_closed || current != _generation) return;
      if (!update) {
        if (!keepDraft) draft.clear();
        book = null;
        includeBook = true;
        _last = null;
        _picked = null;
      }
      _apply(page, version);
    } on Object catch (e) {
      if (current == _generation) {
        errorSaid = (_) => humanError(e);
        if (!_closed && responding) _schedule();
      }
    } finally {
      if (current == _generation) {
        busy = false;
        _publish();
      }
    }
  }

  Future<void> send({
    required Future<bool> Function() consent,
    String? question,
    List<Json> extra = const [],
  }) async {
    final model = selected;
    final prompt = (question ?? draft.text).trim();
    if (_closed ||
        busy ||
        responding ||
        prompt.length < 2 ||
        model == null ||
        !model.enabled) {
      return;
    }
    if (prompt.length > longestMessage) {
      errorSaid = (_) => tooLong;
      _publish();
      return;
    }
    busy = true;
    errorSaid = null;
    _publish();
    try {
      if (model.free && !await consent()) return;
      if (_closed ||
          question == null && draft.text.trim() != prompt ||
          selected?.id != model.id) {
        return;
      }
      thread ??= await remote.create(
        includeBook ? book?.id : null,
        model,
        mode: mode,
        project: project,
      );
      _catalog?.use(model.id);
      if (_closed) return;
      final id = thread!['id'] as String;
      final attachment = bookContext;
      final passage = selection;
      final old = _last;
      final same =
          old != null &&
          old.id == id &&
          old.text == prompt &&
          old.model.id == model.id &&
          mapEquals(old.context, attachment) &&
          mapEquals(old.selection, passage) &&
          const DeepCollectionEquality().equals(old.extra, extra);
      final op = same ? old.op : const Uuid().v4();
      _last = (
        id: id,
        text: prompt,
        model: model,
        op: op,
        context: attachment,
        selection: passage,
        extra: extra,
      );
      final version = _changes;
      final sent = await remote.send(id, prompt, op, model, [
        ?attachment,
        ?passage,
        ...extra,
      ]);
      if (_closed) return;
      _last = null;
      if (question == null) draft.clear();
      if (sent['message'] case final Json row) {
        if (version == _changes && sent['thread'] is Json) {
          thread = sent['thread'] as Json;
        }
        if (!messages.any((v) => v['id'] == row['id'])) _merge([row]);
        _publish();
      }
      final before = _changes;
      final page = await remote.load(id);
      if (!_closed) _apply(page, before);
    } on Object catch (e) {
      errorSaid = (w) => switch (e is ApiFailure ? e.code : '') {
        'ai_project_not_found' => w.aiSendNoProject,
        'permission_denied' => aiTurnedOff,
        'ai_model_required' => w.aiSendNoModel,
        'ai_message_too_long' => tooLong,
        'ai_thread_busy' => w.aiSendBusy,
        'ai_thread_mode_unsupported' => w.aiSendUnsupported,
        _ => humanError(e),
      };
    } finally {
      busy = false;
      if (!_closed && responding) _schedule();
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
      final id = thread!['id'] as String;
      final live = thread!['liveTask'] as String;
      if (feed == null) {
        thread = await remote.stop(id);
      } else {
        await feed!.cancelTask(live);
      }
      if (!_closed) {
        final version = _changes;
        final page = await remote.load(id);
        if (!_closed) _apply(page, version);
      }
    } on Object catch (e) {
      errorSaid = (_) => humanError(e);
    } finally {
      busy = false;
      if (!_closed && responding) _schedule();
      _publish();
    }
  }
}
