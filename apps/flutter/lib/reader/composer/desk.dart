import 'dart:async';

import 'package:collection/collection.dart';
import 'package:material_ui/material_ui.dart';
import 'package:uuid/uuid.dart';

import '../../data/api.dart';
import '../../data/catalog.dart';
import '../../data/chat_drafts.dart';
import '../../data/conversations.dart';
import '../../data/offline/platform_store.dart';
import '../../data/offline/storage.dart';
import '../../domain/chat_attachment.dart';
import '../../domain/chat_draft.dart';
import '../../domain/chat_projects.dart';
import '../ask_controller.dart';
import '../library_session.dart';
import '../notebook/doors.dart';

enum ComposerPanel { none, add, actions, models }

enum ThinkingLevel { faster, balanced, deeper }

class Outgoing extends QueuedWords {
  Outgoing(super.text, super.attachments, super.asked);
  String? problem;

  String get question => composedQuestion(text, attachments, asked: asked);
}

TextEditingValue _words(ChatDraft saved) => TextEditingValue(
  text: saved.text,
  selection: TextSelection.collapsed(offset: saved.cursor ?? saved.text.length),
);

List<Outgoing> _queued(ChatDraft saved) => [
  for (final item in saved.queue)
    Outgoing(item.text, item.attachments, item.asked),
];

class _Moment {
  const _Moment(
    this.ask, {
    required this.attachments,
    required this.queue,
    required this.outgoing,
    required this.spot,
    required this.declined,
    required this.chose,
    required this.recalled,
  });
  final AskMoment ask;
  final List<ChatAttachment> attachments;
  final List<Outgoing> queue;
  final Outgoing? outgoing;
  final double spot;
  final bool declined, chose, recalled;

  _Moment holding(ChatDraft draft) => _Moment(
    ask.holding(_words(draft)),
    attachments: draft.attachments,
    queue: _queued(draft),
    outgoing: outgoing?.problem == null ? outgoing : null,
    spot: spot,
    declined: declined,
    chose: chose,
    recalled: recalled,
  );

  bool get unsent =>
      ask.draft.text.trim().isNotEmpty ||
      attachments.isNotEmpty ||
      queue.isNotEmpty ||
      outgoing != null;
}

class ChatDesk extends ChangeNotifier {
  ChatDesk(
    this.session, {
    required this.consent,
    required this.connect,
    required this.phrase,
    this.resumes = false,
    this.within,
    this.notes,
    QueueStore? store,
  }) : _store = store,
       chat = AskController(
         Conversations(session.api, session.reader.id),
         feed: session.activity,
       ) {
    chat
      ..addListener(_changed)
      ..draft.addListener(_wrote);
    _drafts.follow(_elsewhere);
    focus.addListener(_focused);
    unawaited(chat.refreshModels());
    if (within case final book?) {
      _resting = _continue(book);
      return;
    }
    unawaited(_wake());
    unawaited(_suggest());
  }

  final LibrarySession session;
  final bool resumes;
  final CatalogBook? within;
  final NotesDoors Function()? notes;
  final QueueStore? _store;
  final Future<bool> Function() consent;
  final Future<void> Function() connect;
  final String Function(ChatAction action) phrase;
  final AskController chat;
  final focus = FocusNode(debugLabel: 'Ask');
  final height = ValueNotifier<double>(50);
  final above = ValueNotifier<double>(0);
  late final reach = Listenable.merge([height, above]);
  final writing = ValueNotifier<bool>(true);
  final sent = ValueNotifier<int>(0);
  final moved = ValueNotifier<int>(0);
  final panel = ValueNotifier(ComposerPanel.none);
  final pull = ValueNotifier<double?>(null);
  final fold = ValueNotifier<double>(0);
  final notice = ValueNotifier<double>(0);
  final roomy = ValueNotifier<bool>(false);
  late final _drafts = ChatDrafts.of(
    session,
    () => ChatDrafts(
      _store ?? (session.api.isDisplay ? null : platformStore()),
      ownerKey(session.api.server, session.reader.id, display: false),
    ),
  );

  List<ChatAttachment> attachments = const [];
  List<Outgoing> queue = const [];
  Outgoing? outgoing;
  String? _wanted;
  Completer<void>? _opening;
  bool _unreachable = false, _closed = false, _declined = false;
  bool _wasAnswering = false;
  bool _chose = false, _moving = false, _recalled = false;
  double spot = 0;
  int _screens = 0;
  ({String account, DateTime at})? _readied;
  static const _stillReady = Duration(minutes: 1);
  static const _most = 12;
  final _moments = <String, _Moment>{};
  String _key = '';
  String get place => _key;
  Future<void> _resting = Future.value();
  bool _placed = true;
  bool get placed => _placed;
  Future<void> get settled => _resting;
  static bool _new(String key) =>
      key.isEmpty || key.startsWith('book:') || projectOf(key) != null;

  TextEditingController get draft => chat.draft;
  bool get answering => chat.responding || chat.busy && outgoing != null;
  bool get empty => chat.messages.isEmpty && outgoing == null && !answering;
  bool get offline => session.offline || _unreachable;
  bool get unconnected =>
      chat.models != null &&
      !chat.models!.accounts.any((a) => a.models.any((m) => m.enabled));
  bool get hasDraft => draft.text.trim().isNotEmpty || attachments.isNotEmpty;
  CatalogBook? get book => chat.includeBook ? chat.book : null;
  CatalogBook? get subject {
    if (book case final chosen?) return chosen;
    final id = chat.thread?['book'] as String?, title = bookTitle;
    if (id == null || title == null) return null;
    return CatalogBook.fromJson({'id': id, 'title': title, 'library': ''});
  }

  String? get bookTitle => chat.includeBook ? chat.contextTitle : null;
  int? get chapter => chat.bookContext?['upToChapter'] as int?;

  set reachable(bool value) {
    if (_unreachable == !value) return;
    _unreachable = !value;
    _publish();
    if (!value) return;
    unawaited(chat.refreshModels());
    if (_wanted case final id? when !unsent && !chat.busy) {
      unawaited(_wake(id));
    }
  }

  void _publish() {
    if (!_closed) notifyListeners();
  }

  void shown() {
    _screens++;
    getReady();
  }

  void hidden() => _screens--;

  void getReady() {
    final model = chat.selected;
    if (_closed || _screens == 0 || offline || answering) return;
    if (model == null || !model.enabled) return;
    final now = DateTime.now();
    if (_readied case (
      :final account,
      :final at,
    ) when account == model.id.account && now.difference(at) < _stillReady) {
      return;
    }
    _readied = (account: model.id.account, at: now);
    unawaited(chat.remote.ready(model.id));
  }

  void turnAway() {
    if (!focus.hasFocus) return;
    focus.unfocus(disposition: UnfocusDisposition.previouslyFocusedChild);
  }

  void _focused() {
    if (focus.hasFocus) {
      writing.value = true;
      getReady();
    }
    _publish();
  }

  Future<void> _suggest() async {
    try {
      final home = await session.home;
      if (_closed ||
          _declined ||
          chat.thread != null ||
          chat.book != null ||
          chat.busy) {
        return;
      }
      chat.selectBook(home.askBook);
    } on Object catch (_) {}
  }

  Future<void> _wake([String? known]) async {
    final turn = moved.value;
    final at = known ?? (resumes ? await _drafts.place() : null);
    if (_closed || turn != moved.value) return;
    if (at != null && !_new(at)) {
      _wanted = at;
      if (await _open(at)) _wanted = null;
      return;
    }
    if (at != null) _key = at;
    await _restore(chosen: true);
    _publish();
  }

  Future<void> _continue(CatalogBook book) async {
    _placed = false;
    try {
      await _latest(book);
    } finally {
      _placed = true;
    }
  }

  Future<void> _latest(CatalogBook book) async {
    _blank('book:${book.id}', book);
    await _restore();
    if (_closed || unsent || !_new(_key)) return;
    final turn = moved.value;
    try {
      final chats = await chat.remote.history(book: book.id);
      int at(Json chat) => chat['updatedAt'] as int? ?? 0;
      final last = chats
          .where((chat) => chat['book'] == book.id && chat['mode'] == 'ask')
          .sorted((a, b) => at(b).compareTo(at(a)))
          .firstOrNull;
      if (last == null || _closed || turn != moved.value) return;
      if (unsent || chat.busy || !_new(_key)) return;
      await _open(last['id'] as String);
    } on Object catch (_) {}
  }

  Future<void> _restore({bool chosen = false}) async {
    final key = _key;
    final saved = await _drafts.read(key);
    if (_closed || key != _key) return;
    _recalled = true;
    if (saved == null || unsent) return;
    if (_new(key)) {
      if (!saved.unsent && saved.queue.isEmpty && !chosen) return;
      _seat(saved);
    }
    spot = saved.spot;
    attachments = saved.attachments;
    queue = _queued(saved);
    final moving = _moving;
    _moving = true;
    draft.value = _words(saved);
    _moving = moving;
    _publish();
    _resend();
  }

  void _seat(ChatDraft saved) {
    _chose = true;
    chat.pick(saved.model);
    final book = saved.book;
    if (book == null) {
      _declined = true;
      return chat.selectBook(null);
    }
    chat.selectBook(
      CatalogBook.fromJson({'id': book.id, 'title': book.title, 'library': ''}),
    );
    unawaited(_fill(book.id));
  }

  Future<void> _fill(String id) async {
    try {
      final book = await session.catalog.book(id);
      if (!_closed && chat.thread == null && chat.book?.id == id) {
        chat.selectBook(book);
      }
    } on Object catch (_) {}
  }

  ChatDraft get _record {
    final failed = !hasDraft && outgoing?.problem != null ? outgoing : null;
    final fresh = chat.thread == null && (unsent || _chose);
    final at = draft.selection.baseOffset;
    return ChatDraft(
      failed?.text ?? draft.text,
      failed?.attachments ?? attachments,
      cursor: failed == null && at >= 0 && at < draft.text.length ? at : null,
      book: fresh && chat.book != null
          ? (id: chat.book!.id, title: chat.book!.title)
          : null,
      model: fresh ? chat.picked : null,
      queue: queue,
      spot: chat.thread == null ? 0 : spot,
    );
  }

  bool get unsent => hasDraft || queue.isNotEmpty || outgoing != null;

  ChatDraft? draftOf(String key) {
    final found = key == _key && !_moving ? _record : _drafts.all[key];
    return found != null && found.unsent ? found : null;
  }

  void _wrote() {
    if (!_moving) _keep();
  }

  void _keep() {
    if (!_recalled && !unsent) return;
    unawaited(
      _drafts.keep(
        _key,
        _record,
        place: resumes ? _wanted ?? _key : null,
        by: _elsewhere,
      ),
    );
  }

  void _elsewhere(String key, ChatDraft next) {
    if (_closed) return;
    if (_moments[key] case final saved?) _moments[key] = saved.holding(next);
    if (key == _key) {
      final moving = _moving;
      _moving = true;
      attachments = next.attachments;
      queue = _queued(next);
      if (outgoing?.problem != null) outgoing = null;
      draft.value = _words(next);
      _moving = moving;
    }
    _publish();
  }

  void rest(double at) {
    if (spot == at || _moving) return;
    spot = at;
    _keep();
  }

  String _hold() {
    _moments
      ..remove(_key)
      ..[_key] = _Moment(
        chat.moment,
        attachments: attachments,
        queue: queue,
        outgoing: outgoing,
        spot: spot,
        declined: _declined,
        chose: _chose,
        recalled: _recalled,
      );
    while (_moments.length > _most) {
      _moments.remove(
        _moments.entries.where((e) => !e.value.unsent).firstOrNull?.key ??
            _moments.keys.first,
      );
    }
    _keep();
    return _key;
  }

  void _show(String key, _Moment saved) {
    _moving = true;
    _key = key;
    chat.project = projectOf(key);
    _recalled = saved.recalled;
    attachments = saved.attachments;
    queue = saved.queue;
    outgoing = saved.outgoing;
    spot = saved.spot;
    _declined = saved.declined;
    _chose = saved.chose;
    _wasAnswering = false;
    moved.value++;
    chat.resume(saved.ask);
    _moving = false;
    _keep();
    _publish();
    if (_recalled) {
      _resend();
    } else {
      unawaited(_restore(chosen: true));
    }
  }

  void _blank(String key, [CatalogBook? book]) {
    _moving = true;
    _key = key;
    chat.project = projectOf(key);
    _recalled = _declined = _chose = _wasAnswering = false;
    attachments = const [];
    queue = const [];
    outgoing = null;
    spot = 0;
    moved.value++;
    chat.reset(book);
    _moving = false;
  }

  void _resend() {
    if (queue.isNotEmpty && !_moving && !chat.responding) {
      scheduleMicrotask(_next);
    }
  }

  void _changed() {
    if (_closed) return;
    final id = chat.thread?['id'] as String?;
    if (id != null && id != _key && !chat.busy && !_moving && _new(_key)) {
      unawaited(_drafts.keep(_key, const ChatDraft('', []), by: _elsewhere));
      _moments.remove(_key);
      _key = id;
      _recalled = true;
      _keep();
    }
    if (chat.picked != null && !_chose && !_moving) {
      _chose = true;
      _keep();
    }
    final answering = chat.responding;
    if (_wasAnswering && !answering && queue.isNotEmpty) {
      scheduleMicrotask(_next);
    }
    _wasAnswering = answering;
    getReady();
    _publish();
  }

  List<ChatAttachment>? _refusedBeside;

  bool get full => attachments.length >= ChatAttachment.most;
  bool get refused => full && identical(_refusedBeside, attachments);

  void refuse() {
    _refusedBeside = attachments;
    _publish();
  }

  void attach(ChatAttachment item) {
    if (full) return refuse();
    attachments = [...attachments, item];
    writing.value = true;
    _wrote();
    _publish();
  }

  void detach(ChatAttachment item) {
    attachments = [
      for (final old in attachments)
        if (!identical(old, item)) old,
    ];
    _wrote();
    _publish();
  }

  void useBook(CatalogBook? next) {
    _declined = next == null;
    _chose = true;
    if (next == null) {
      chat.removeBook();
    } else if (chat.thread == null) {
      chat.selectBook(next);
    } else if (chat.thread?['book'] == next.id) {
      chat.restoreBook();
    } else {
      attach(
        ChatAttachment(
          kind: AttachmentKind.book,
          title: next.title,
          book: next.id,
        ),
      );
    }
    _keep();
  }

  void write(String words) {
    final before = draft.text.trimRight();
    final line = before.isEmpty ? words : '$before $words';
    draft.value = TextEditingValue(
      text: line,
      selection: TextSelection.collapsed(offset: line.length),
    );
  }

  void clear() {
    panel.value = ComposerPanel.none;
    draft.clear();
    attachments = const [];
    _keep();
    _publish();
  }

  Future<void> send({
    String? words,
    ChatAction? action,
    List<ChatAttachment>? about,
  }) async {
    final drafted = words == null && about == null;
    final item = Outgoing(
      (drafted ? draft.text : words ?? '').trim(),
      drafted ? attachments : about ?? const [],
      action == null ? null : phrase(action),
    );
    if (item.question.trim().length < 2 || offline) return;
    if (chat.selected?.enabled != true) return connect();
    if (drafted) clear();
    if (chat.responding || chat.busy) {
      queue = [...queue, item];
      _keep();
      _publish();
      return;
    }
    await _deliver(item);
  }

  void unqueue(Outgoing item) {
    queue = [
      for (final waiting in queue)
        if (!identical(waiting, item)) waiting,
    ];
    _keep();
    _publish();
  }

  void _next() {
    if (_closed || _moving || chat.responding || chat.busy || queue.isEmpty) {
      return;
    }
    final item = queue.first;
    queue = queue.sublist(1);
    _keep();
    unawaited(_deliver(item));
  }

  Future<void> _deliver(Outgoing item) async {
    item.problem = null;
    outgoing = item;
    sent.value++;
    _publish();
    final before = chat.messages.length;
    await chat.send(
      consent: consent,
      question: item.question,
      extra: [for (final part in item.attachments) ?part.context],
    );
    if (_closed) return;
    if (chat.messages.length > before && chat.error == null) {
      outgoing = null;
    } else {
      item.problem = chat.error ?? '';
    }
    _keep();
    _publish();
  }

  Future<void> retry() async {
    final item = outgoing;
    if (item == null || item.problem == null || chat.busy) return;
    await _deliver(item);
  }

  void takeBack() {
    final item = outgoing;
    if (item == null || chat.busy) return;
    outgoing = null;
    chat.errorSaid = null;
    attachments = [...item.attachments, ...attachments];
    if (item.text.isNotEmpty) {
      draft.value = TextEditingValue(
        text: item.text,
        selection: TextSelection.collapsed(offset: item.text.length),
      );
    }
    _publish();
    focus.requestFocus();
  }

  Map<String, ChatDraft> get begun => {
    for (final MapEntry(:key, :value) in _drafts.all.entries)
      if (_new(key) && value.unsent) key: value,
  };

  String? get waiting {
    if (_new(_key) && unsent) return _key;
    if (draftOf('') != null) return '';
    return {
      ..._drafts.all.keys,
      ..._moments.keys,
    }.where((key) => _new(key) && draftOf(key) != null).lastOrNull;
  }

  void fresh() {
    if (chat.busy) return;
    writing.value = true;
    renew();
  }

  void renew() {
    if (chat.busy) return;
    if (within case final book?) return startIn(book);
    panel.value = ComposerPanel.none;
    _wanted = null;
    if (waiting case final key?) {
      if (key == _key) return _publish();
      return unawaited(back(key));
    }
    if (_key.isNotEmpty) _hold();
    final keep = chat.book;
    _blank('', keep);
    _recalled = true;
    if (keep == null) unawaited(_suggest());
  }

  void startIn(CatalogBook book) {
    final key = 'book:${book.id}';
    if (chat.busy || _key == key) return;
    panel.value = ComposerPanel.none;
    writing.value = true;
    _wanted = null;
    _hold();
    if (_moments[key] case final saved?) return _show(key, saved);
    _blank(key, book);
    unawaited(_restore());
    if (book.library.isEmpty) unawaited(_fill(book.id));
  }

  void startWithin(String project) {
    final key = projectPlace(project);
    if (chat.busy || _key == key) return;
    panel.value = ComposerPanel.none;
    writing.value = true;
    _wanted = null;
    _hold();
    if (_moments[key] case final saved?) return _show(key, saved);
    _blank(key);
    unawaited(_restore());
  }

  void begin([CatalogBook? book]) {
    if (chat.busy) return;
    panel.value = ComposerPanel.none;
    writing.value = true;
    _wanted = null;
    _hold();
    final taken = draftOf('') != null;
    _blank(taken ? 'book:${const Uuid().v4()}' : '', book);
    _recalled = true;
  }

  bool get opens => _opening != null;
  Future<void> get opened async {
    while (_opening != null) {
      await _opening!.future;
    }
  }

  Future<void> open(String id, {bool writing = true}) async {
    if (opens) await opened;
    if (_closed || chat.busy) return;
    panel.value = ComposerPanel.none;
    if (writing) this.writing.value = true;
    _wanted = null;
    await _open(id);
  }

  Future<bool> _open(String id) async {
    if (_key == id && chat.thread != null) {
      await chat.load(id, update: true);
      return true;
    }
    final from = _hold();
    if (_moments[id] case final saved?) {
      _show(id, saved);
      return true;
    }
    _blank(id);
    _moving = true;
    final opening = _opening = Completer<void>();
    try {
      final loading = chat.load(id, keepDraft: true);
      await _restore();
      await loading;
    } finally {
      _moving = false;
      _opening = null;
      opening.complete();
    }
    if (_closed) return false;
    if (chat.thread?['id'] == id) {
      _keep();
      _publish();
      _resend();
      return true;
    }
    final problem = chat.errorSaid;
    if (_moments[from] case final saved?) _show(from, saved);
    chat.errorSaid = problem;
    _publish();
    return false;
  }

  Future<void> back(String key) async {
    if (key == _key || chat.busy) return;
    if (!_new(key)) {
      await _open(key);
      return;
    }
    _hold();
    if (_moments[key] case final saved?) return _show(key, saved);
    _blank(key);
    await _restore(chosen: true);
  }

  void forget(String id) {
    _moments.remove(id);
    unawaited(_drafts.keep(id, const ChatDraft('', []), by: _elsewhere));
  }

  @override
  void dispose() {
    if (!_moving) _keep();
    _drafts.leave(_elsewhere);
    _closed = true;
    chat.dispose();
    focus.dispose();
    height.dispose();
    above.dispose();
    writing.dispose();
    sent.dispose();
    moved.dispose();
    panel.dispose();
    pull.dispose();
    fold.dispose();
    roomy.dispose();
    super.dispose();
  }
}
