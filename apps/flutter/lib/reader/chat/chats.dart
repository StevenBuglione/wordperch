import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/conversations.dart';
import '../../data/task_feed.dart';
import '../../domain/chat_history.dart';
import '../../kit.dart';
import '../account_controls.dart' show confirmChange;
import '../components.dart';
import '../i18n/language.dart';
import 'chat_row.dart';
import 'chat_words.dart';

class Chats extends StatefulWidget {
  const Chats(
    this.remote, {
    required this.active,
    this.feed,
    this.close,
    required this.open,
    super.key,
  });
  final Conversations remote;
  final TaskFeed? feed;
  final VoidCallback? close;
  final bool active;
  final Future<void> Function(String?) open;
  @override
  State<Chats> createState() => _ChatsState();
}

class _ChatsState extends State<Chats> {
  final scroll = ScrollController();
  Timer? timer;
  StreamSubscription<Json>? subscription;
  Timer? debounce;
  void event(Json e) {
    if (!mounted || !widget.active || writing || e['type'] == 'message') return;
    debounce?.cancel();
    debounce = Timer(const Duration(milliseconds: 120), reload);
  }

  int request = 0;
  bool writing = false;
  List<Json>? rows;
  Map<String, Json> tasks = {};
  Retold? errorSaid;
  String? get error => errorSaid?.call(shownWords);
  int now = DateTime.now().millisecondsSinceEpoch;
  @override
  void initState() {
    super.initState();
    subscription = widget.feed?.conversation.listen(event);
    unawaited(reload());
  }

  @override
  void didUpdateWidget(Chats old) {
    super.didUpdateWidget(old);
    if (old.active != widget.active) {
      if (widget.active) {
        unawaited(reload());
      } else {
        cancel();
      }
    }
  }

  void cancel() {
    request++;
    timer?.cancel();
    debounce?.cancel();
  }

  @override
  void dispose() {
    cancel();
    unawaited(subscription?.cancel());
    scroll.dispose();
    super.dispose();
  }

  Future<void> reload() async {
    cancel();
    if (!mounted || !widget.active || writing) return;
    final version = request;
    try {
      final next = await widget.remote.history();
      if (version != request) return;
      final live = next.any(
        (row) => row['liveTask'] != null && row['archived'] != true,
      );
      Map<String, Json> jobs = {};
      if (live) {
        try {
          jobs = widget.feed?.connected == true
              ? widget.feed!.state.tasks
              : await widget.remote.tasks();
        } on Object catch (_) {}
      }
      if (version != request) return;
      setState(() {
        rows = next;
        tasks = jobs;
        errorSaid = null;
        now = DateTime.now().millisecondsSinceEpoch;
      });
      if (live) {
        timer = Timer.periodic(const Duration(seconds: 1), (tick) {
          if (tick.tick % 3 == 0 && widget.feed?.connected != true) {
            unawaited(reload());
          } else {
            setState(() => now = DateTime.now().millisecondsSinceEpoch);
          }
        });
      }
    } on Object catch (e) {
      if (version == request) setState(() => errorSaid = (_) => humanError(e));
    }
  }

  Future<void> open(String? id) async {
    cancel();
    await widget.open(id);
    if (mounted) await reload();
  }

  Future<void> options(BuildContext anchor, ChatSummary thread) async {
    if (writing || widget.remote.api.isDisplay || displayOf(context).couch) {
      return;
    }
    final action = await chatOptions(anchor, thread);
    if (!mounted || action == null) return;
    cancel();
    writing = true;
    try {
      switch (action) {
        case ThreadAction.pin:
          await widget.remote.change(thread.id, pinned: !thread.pinned);
        case ThreadAction.delete:
          final confirmed = await confirmChange(
            context,
            (w) => w.aiDeleteChat,
            (_) => thread.title,
            (w) => w.adminDelete,
          );
          if (mounted && confirmed) await widget.remote.remove(thread.id);
      }
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      writing = false;
      if (mounted) await reload();
    }
  }

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context), tv = d.couch;
    final pad = widget.close != null
        ? (tv ? 28.0 : 16.0)
        : tv
        ? 90.0
        : d.mobile
        ? 16.0
        : 40.0;
    return Align(
      alignment: Alignment.topCenter,
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: tv ? 1740 : 760),
        child: Column(
          children: [
            Padding(
              padding: EdgeInsets.fromLTRB(
                pad,
                d.short
                    ? 4
                    : tv
                    ? 6
                    : d.mobile
                    ? 18
                    : 16,
                pad,
                tv ? 12 : 8,
              ),
              child: Row(
                spacing: 12,
                children: [
                  Expanded(
                    child: Semantics(
                      header: true,
                      child: text(
                        context.words.appTabChats,
                        d.mobile && !d.short
                            ? 28
                            : tv
                            ? 42
                            : widget.close != null
                            ? 24
                            : d.mobile
                            ? 28
                            : 40,
                        bold: true,
                        lines: 1,
                      ),
                    ),
                  ),
                  if (d.touchTools && !d.short)
                    GlassSurface(
                      child: Row(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          circle(
                            context.words.aiNewChat,
                            Icons.edit_square,
                            () => open(null),
                            flat: true,
                          ),
                          if (widget.close case final close?)
                            circle(
                              context.words.commonClose,
                              Icons.close,
                              close,
                              flat: true,
                            ),
                        ],
                      ),
                    )
                  else ...[
                    circle(
                      context.words.aiNewChat,
                      Icons.edit_outlined,
                      () => open(null),
                      flat: true,
                      size: tv ? 62 : 44,
                    ),
                    if (widget.close case final close?)
                      circle(
                        context.words.commonClose,
                        Icons.close,
                        close,
                        flat: true,
                        size: tv ? 62 : 44,
                      ),
                  ],
                ],
              ),
            ),
            Expanded(child: content(tv, pad)),
          ],
        ),
      ),
    );
  }

  Widget content(bool tv, double pad) {
    final d = displayOf(context);
    if (error != null) return Notice(error!, retry: reload);
    if (rows == null) {
      return const Center(child: CircularProgressIndicator.adaptive());
    }
    final groups = chatGroups(rows!, now);
    if (groups.isEmpty) {
      return ListView(
        padding: EdgeInsets.symmetric(horizontal: pad, vertical: 32),
        children: [
          text(context.words.aiChatsEmptyTitle, tv ? 32 : 20, bold: true),
          gap(8),
          text(context.words.aiChatsEmptyBody, tv ? 24 : 15, color: muted),
        ],
      );
    }
    return ListView.custom(
      controller: scroll,
      padding: EdgeInsets.fromLTRB(pad, 0, pad, 24),
      childrenDelegate: SliverChildListDelegate([
        for (final entry in groups.entries) ...[
          Padding(
            padding: EdgeInsets.fromLTRB(4, tv ? 24 : 16, 0, 6),
            child: Semantics(
              header: true,
              child: text(
                entry.key.label(context.words),
                tv
                    ? 22
                    : d.mobile && !d.short
                    ? 15
                    : 13,
                color: muted,
                bold: true,
              ),
            ),
          ),
          for (final t in entry.value)
            ChatRow(
              t,
              tasks[t.live],
              now,
              key: ValueKey(t.id),
              open: () => open(t.id),
              menu: (anchor) => options(anchor, t),
            ),
        ],
      ]),
    );
  }
}
