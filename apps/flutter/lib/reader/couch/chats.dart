import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart' show Json;
import '../../data/catalog.dart';
import '../../data/conversations.dart';
import '../../domain/chat_history.dart';
import '../../kit.dart';
import '../../speech/dictation.dart';
import '../ask_controller.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'opening.dart';
import 'panes.dart';
import 'rows.dart';
import 'talk.dart';

class CouchChats extends StatefulWidget {
  const CouchChats(
    this.session, {
    required this.active,
    this.onThread,
    this.speech,
    super.key,
  });
  final LibrarySession session;
  final bool active;
  final ValueChanged<String>? onThread;
  final Dictation? speech;

  @override
  State<CouchChats> createState() => CouchChatsState();
}

class CouchChatsState extends State<CouchChats> {
  late final _remote = Conversations(
    widget.session.api,
    widget.session.reader.id,
  );
  final _panes = GlobalKey<CouchPanesState>();
  final _rows = <String, FocusNode>{};
  final _new = FocusNode(debugLabel: 'New chat');
  GlobalKey<CouchTalkState> _talk = GlobalKey();
  late AskController _chat;
  StreamSubscription<Json>? _events;
  Timer? _settle, _refresh, _connecting;
  List<Json>? _history;
  String? _error, _open;
  bool _chosen = false, _knowsAccount = false, _account = true;
  bool _writing = false;

  @override
  void initState() {
    super.initState();
    _chat = _start();
    _events = widget.session.activity?.conversation.listen((event) {
      if (event['type'] != 'message') _soon();
    });
    if (widget.active) unawaited(_load());
  }

  @override
  void didUpdateWidget(CouchChats oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.active && !oldWidget.active) {
      unawaited(_load());
      _askAccount(_chat);
    }
  }

  @override
  void dispose() {
    unawaited(_events?.cancel());
    _settle?.cancel();
    _refresh?.cancel();
    _connecting?.cancel();
    _chat
      ..removeListener(_said)
      ..dispose();
    _new.dispose();
    for (final node in _rows.values) {
      node.dispose();
    }
    super.dispose();
  }

  AskController _start() {
    final chat = AskController(_remote, feed: widget.session.activity)
      ..addListener(_said);
    _askAccount(chat);
    return chat;
  }

  void _askAccount(AskController chat) =>
      unawaited(chat.refreshModels().whenComplete(() => _checkAccount(chat)));

  void _checkAccount(AskController chat) {
    if (!mounted || chat != _chat) return;
    _connecting?.cancel();
    if (!chat.canAsk && widget.active) {
      _connecting = Timer(_again, () => _askAccount(chat));
    }
    if (_knowsAccount && _account == chat.canAsk) return;
    setState(() {
      _knowsAccount = true;
      _account = chat.canAsk;
    });
  }

  void _said() {
    final id = _chat.thread?['id'] as String?;
    if (id == null) return;
    final writing = _chat.responding;
    if (writing != _writing) {
      setState(() => _writing = writing);
      _soon();
    }
    if (id == _open) return;
    _open = id;
    widget.onThread?.call(id);
    _soon();
  }

  static const _again = Duration(seconds: 5);

  bool _writes(ChatSummary chat) =>
      chat.id == _open && _chat.thread?['id'] == chat.id
      ? _chat.responding
      : chat.live != null;

  void _soon([Duration after = const Duration(milliseconds: 150)]) {
    _refresh?.cancel();
    if (!widget.active) return;
    _refresh = Timer(after, () => unawaited(_load()));
  }

  Future<void> _load() async {
    try {
      final rows = await _remote.history();
      if (!mounted) return;
      setState(() {
        _history = rows;
        _error = null;
      });
      final newest = _groups.values.firstOrNull?.firstOrNull;
      if (!_chosen && newest != null) _show(newest.id);
      if (rows.any((row) => row['liveTask'] != null)) _soon(_again);
    } on Object catch (e) {
      if (mounted) setState(() => _error = humanError(e));
    }
  }

  Map<String, List<ChatSummary>> get _groups =>
      chatGroups(_history ?? const [], DateTime.now().millisecondsSinceEpoch);

  void _show(String? id) {
    _settle?.cancel();
    _chosen = true;
    if (id == _open && (id != null || _chat.messages.isEmpty)) return;
    final old = _chat..removeListener(_said);
    setState(() {
      _open = id;
      _talk = GlobalKey();
      _chat = _start();
    });
    WidgetsBinding.instance.addPostFrameCallback((_) => old.dispose());
    if (id != null) {
      widget.onThread?.call(id);
      unawaited(_chat.load(id));
    }
  }

  void _look(String? id, bool focused) {
    _settle?.cancel();
    if (!focused || id == _open) return;
    _settle = Timer(const Duration(milliseconds: 320), () => _show(id));
  }

  void _enter(String? id) {
    _show(id);
    WidgetsBinding.instance.addPostFrameCallback(
      (_) => _panes.currentState?.toDetail(),
    );
  }

  void start({String? id, CatalogBook? book, String? question}) {
    _show(id);
    if (id == null) {
      if (_chat.messages.isNotEmpty) _show(null);
      if (book != null) _chat.selectBook(book);
    }
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _panes.currentState?.toDetail();
      if (question != null) _talk.currentState?.ask(question);
    });
  }

  bool back() =>
      (_talk.currentState?.back() ?? false) ||
      (_panes.currentState?.back() ?? false);

  FocusNode? get _home => _rows[_open] ?? (_account ? _new : null);

  FocusNode _node(String id) =>
      _rows.putIfAbsent(id, () => FocusNode(debugLabel: 'Chat'));

  String _when(BuildContext context, String group) => switch (group) {
    'Pinned' => context.words.aiGroupPinned,
    'Today' => context.words.aiGroupToday,
    'Yesterday' => context.words.aiGroupYesterday,
    'This week' => context.words.aiGroupThisWeek,
    _ => context.words.aiGroupEarlier,
  };

  @override
  Widget build(BuildContext context) {
    if (_error == null && (_history == null || !_knowsAccount)) {
      return const Center(child: CircularProgressIndicator());
    }
    return !_account && (_history?.isEmpty ?? false)
        ? CouchNote(
            context.words.couchConnectToAsk,
            null,
            icon: Icons.chat_bubble_outline,
            alone: true,
          )
        : _chats(context);
  }

  Widget _chats(BuildContext context) => CouchPanes(
    key: _panes,
    home: () => _home,
    enter: () => _talk.currentState?.entry,
    list: _list(context),
    detail: CouchTalk(
      widget.session,
      _chat,
      active: widget.active,
      openChat: _show,
      speech: widget.speech,
      key: _talk,
    ),
  );

  Widget _list(BuildContext context) {
    final words = context.words;
    return CustomScrollView(
      slivers: [
        const SliverPadding(padding: EdgeInsets.only(top: CouchScroll.lead)),
        if (_account)
          SliverToBoxAdapter(
            child: CouchRow(
              words.couchNewQuestion,
              () => _enter(null),
              icon: Icons.add_rounded,
              here: _open == null && _chosen,
              focusNode: _new,
              focusChanged: (on) => _look(null, on),
            ),
          ),
        if (_error != null && _history == null)
          SliverToBoxAdapter(
            child: CouchRow(
              words.commonTryAgain,
              () => unawaited(_load()),
              detail: _error,
              icon: Icons.refresh,
            ),
          ),
        if (_history?.isEmpty ?? false)
          SliverToBoxAdapter(
            child: Padding(
              padding: const EdgeInsets.fromLTRB(
                CouchRow.inset,
                24,
                CouchRow.inset,
                0,
              ),
              child: text(
                words.couchNoChats,
                CouchText.body,
                color: muted,
                height: 1.4,
              ),
            ),
          ),
        for (final MapEntry(key: group, value: chats) in _groups.entries) ...[
          SliverToBoxAdapter(child: couchLabel(_when(context, group))),
          SliverList.builder(
            itemCount: chats.length,
            itemBuilder: (context, i) {
              final chat = chats[i];
              return CouchRow(
                chat.title,
                () => _enter(chat.id),
                detail: _writes(chat)
                    ? words.couchWriting
                    : chat.project ?? chat.book,
                here: chat.id == _open,
                focusNode: _node(chat.id),
                focusChanged: (on) => _look(chat.id, on),
                key: ValueKey(chat.id),
              );
            },
          ),
        ],
        SliverPadding(
          padding: EdgeInsets.only(bottom: CouchScroll.foot(context)),
        ),
      ],
    );
  }
}
