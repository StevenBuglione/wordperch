import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/chat_drafts.dart';
import '../../data/conversations.dart';
import '../../data/offline/platform_store.dart';
import '../../data/offline/storage.dart';
import '../../domain/chat_attachment.dart';
import '../ask_controller.dart';
import '../library_session.dart';

enum ComposerPanel { none, add, actions, models }

enum ThinkingLevel { faster, balanced, deeper }

class Outgoing {
  Outgoing(this.text, this.attachments, this.asked);
  final String text;
  final List<ChatAttachment> attachments;
  final String? asked;
  String? problem;

  String get question => composedQuestion(text, attachments, asked: asked);
}

class ChatDesk extends ChangeNotifier {
  ChatDesk(
    this.session, {
    required this.consent,
    required this.connect,
    required this.phrase,
  }) : chat = AskController(
         Conversations(session.api, session.reader.id),
         feed: session.activity,
       ) {
    chat
      ..addListener(_changed)
      ..draft.addListener(_wrote);
    focus.addListener(_focused);
    unawaited(chat.refreshModels());
    unawaited(_restore());
    unawaited(_suggest());
  }

  final LibrarySession session;
  final Future<bool> Function() consent;
  final Future<void> Function() connect;
  final String Function(ChatAction action) phrase;
  final AskController chat;
  final focus = FocusNode(debugLabel: 'Ask');
  final height = ValueNotifier<double>(50);
  final writing = ValueNotifier<bool>(true);
  final sent = ValueNotifier<int>(0);
  final moved = ValueNotifier<int>(0);
  final panel = ValueNotifier(ComposerPanel.none);
  late final _drafts = ChatDrafts(
    platformStore(),
    ownerKey(session.api.server, session.reader.id, display: false),
  );

  List<ChatAttachment> attachments = const [];
  List<Outgoing> queue = const [];
  Outgoing? outgoing;
  bool _unreachable = false, _closed = false, _declined = false;
  bool _wasAnswering = false;
  Timer? _saving;
  String _key = '';

  TextEditingController get draft => chat.draft;
  bool get answering => chat.responding || chat.busy && outgoing != null;
  bool get empty => chat.messages.isEmpty && outgoing == null && !answering;
  bool get offline => session.offline || _unreachable;
  bool get unconnected =>
      chat.models != null &&
      !chat.models!.accounts.any((a) => a.models.any((m) => m.enabled));
  bool get hasDraft => draft.text.trim().isNotEmpty || attachments.isNotEmpty;
  CatalogBook? get book => chat.includeBook ? chat.book : null;
  String? get bookTitle => chat.includeBook ? chat.contextTitle : null;
  int? get chapter => chat.bookContext?['upToChapter'] as int?;

  set reachable(bool value) {
    if (_unreachable == !value) return;
    _unreachable = !value;
    _publish();
    if (value) unawaited(chat.refreshModels());
  }

  void _publish() {
    if (!_closed) notifyListeners();
  }

  void _focused() {
    if (focus.hasFocus) writing.value = true;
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

  Future<void> _restore() async {
    final key = _key;
    final saved = await _drafts.read(key);
    if (_closed || key != _key || hasDraft || saved == null) return;
    attachments = saved.attachments;
    draft.value = TextEditingValue(
      text: saved.text,
      selection: TextSelection.collapsed(offset: saved.text.length),
    );
    _publish();
  }

  void _wrote() {
    _saving?.cancel();
    _saving = Timer(const Duration(milliseconds: 500), _keep);
  }

  void _keep() {
    _saving?.cancel();
    _saving = null;
    unawaited(_drafts.keep(_key, ChatDraft(draft.text, attachments)));
  }

  void _changed() {
    if (_closed) return;
    final id = chat.thread?['id'] as String?;
    if (id != null && id != _key && !chat.busy) _key = id;
    final answering = chat.responding;
    if (_wasAnswering && !answering && queue.isNotEmpty) {
      scheduleMicrotask(_next);
    }
    _wasAnswering = answering;
    _publish();
  }

  void attach(ChatAttachment item) {
    if (attachments.length >= ChatAttachment.most) return;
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

  Future<void> send({String? words, ChatAction? action}) async {
    final item = Outgoing(
      (words ?? draft.text).trim(),
      words == null ? attachments : const [],
      action == null ? null : phrase(action),
    );
    if (item.question.trim().length < 2 || offline) return;
    if (chat.selected?.enabled != true) return connect();
    if (words == null) clear();
    if (chat.responding || chat.busy) {
      queue = [...queue, item];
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
    _publish();
  }

  void _next() {
    if (_closed || chat.responding || chat.busy || queue.isEmpty) return;
    final item = queue.first;
    queue = queue.sublist(1);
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
    chat.error = null;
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

  void fresh([CatalogBook? book]) {
    if (chat.busy) return;
    panel.value = ComposerPanel.none;
    _keep();
    moved.value++;
    final keep = book ?? chat.book;
    _key = '';
    queue = const [];
    outgoing = null;
    attachments = const [];
    writing.value = true;
    chat.reset(keep);
    if (keep == null) unawaited(_suggest());
    unawaited(_restore());
  }

  Future<void> open(String id) async {
    if (chat.busy) return;
    panel.value = ComposerPanel.none;
    _keep();
    moved.value++;
    _key = id;
    queue = const [];
    outgoing = null;
    attachments = const [];
    writing.value = true;
    await chat.load(id);
    if (!_closed) await _restore();
  }

  @override
  void dispose() {
    _keep();
    _closed = true;
    chat.dispose();
    focus.dispose();
    height.dispose();
    writing.dispose();
    sent.dispose();
    moved.dispose();
    panel.dispose();
    super.dispose();
  }
}
