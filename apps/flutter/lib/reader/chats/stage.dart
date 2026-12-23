import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/chat_shelf.dart';
import '../../ui/pane_stack.dart';
import '../account_controls.dart' show confirmChange;
import '../i18n/language.dart';
import '../phone_chrome.dart';
import 'arriving.dart';
import 'dock_edge.dart';
import 'page.dart';
import 'room_page.dart';
import 'rooms.dart';

class ChatStage extends StatefulWidget {
  const ChatStage(
    this.rooms, {
    required this.active,
    required this.history,
    required this.toggleHistory,
    required this.talk,
    required this.study,
    required this.safeBottom,
    super.key,
  });
  final ChatRooms rooms;
  final bool active, history;
  final ValueChanged<bool> toggleHistory;
  final VoidCallback study;
  final double safeBottom;
  final Widget Function(VoidCallback? back) talk;

  @override
  State<ChatStage> createState() => ChatStageState();
}

class ChatStageState extends State<ChatStage> {
  ChatRooms get rooms => widget.rooms;
  bool moving = false, typing = false;

  @override
  void initState() {
    super.initState();
    rooms.desk.writing.addListener(_wrote);
    rooms.desk.sent.addListener(_sent);
    unawaited(rooms.load());
    if (widget.history) _arrange();
  }

  @override
  void didUpdateWidget(ChatStage oldWidget) {
    super.didUpdateWidget(oldWidget);
    final shown = widget.history && widget.active;
    if (shown && !(oldWidget.history && oldWidget.active)) {
      unawaited(rooms.load());
    }
    if (oldWidget.history == widget.history) return;
    if (widget.history) {
      typing = rooms.desk.focus.hasFocus;
      rooms.depart();
    }
    _arrange();
  }

  @override
  void dispose() {
    rooms.desk.writing.removeListener(_wrote);
    rooms.desk.sent.removeListener(_sent);
    super.dispose();
  }

  void _arrange() {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      moving = true;
      final desk = rooms.desk;
      if (widget.history) {
        desk.focus.unfocus();
        unawaited(rooms.settle());
      } else if (rooms.through && typing) {
        desk.focus.requestFocus();
      }
      desk.writing.value = !widget.history || rooms.room != null;
      if (!widget.history) typing = false;
      moving = false;
    });
  }

  void _wrote() {
    if (moving || !widget.history || rooms.room != null) return;
    if (rooms.desk.writing.value) _fresh();
  }

  void _sent() {
    if (widget.history) widget.toggleHistory(false);
  }

  void _fresh() {
    moving = true;
    rooms
      ..fromList = true
      ..through = false;
    rooms.desk.fresh();
    moving = false;
    widget.toggleHistory(false);
  }

  Future<void> _choose(SavedChat chat) async {
    if (chat.later) {
      final w = context.words;
      final sure = await confirmChange(
        context,
        w.aiChatsLaterOpenTitle,
        w.aiChatsLaterOpenBody,
        w.aiChatsLaterOpen,
      );
      if (!sure || !mounted) return;
    }
    _open(chat);
  }

  void _open(SavedChat chat) {
    moving = true;
    final opening = rooms.open(chat);
    moving = false;
    widget.toggleHistory(false);
    unawaited(
      opening.then((opened) {
        if (mounted && !opened) widget.toggleHistory(true);
      }),
    );
  }

  void _rested() {
    if (!widget.history || rooms.room == null) return;
    moving = true;
    rooms.seat();
    moving = false;
  }

  void _back() {
    rooms.through = true;
    widget.toggleHistory(false);
  }

  void _pulled(double? at) {
    if (rooms.room != null) return;
    rooms.through = true;
    rooms.desk.pull.value = at;
  }

  void enter(ChatRoom room) {
    moving = true;
    rooms.enter(room);
    rooms.desk.writing.value = true;
    moving = false;
  }

  void _leave() {
    moving = true;
    rooms.leave();
    moving = false;
  }

  void _watch() {
    rooms.watching = widget.active && !widget.history
        ? rooms.arriving?.id ?? (rooms.desk.chat.thread?['id'] as String?)
        : null;
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([rooms, rooms.desk]),
    builder: (context, _) {
      _watch();
      final room = rooms.room;
      return DockLine(
        rooms.desk,
        safeBottom: widget.safeBottom,
        raised: widget.history && rooms.canReturn,
        child: PaneStack(
          [
            Pane(
              const ValueKey('chats'),
              ChatsPage(
                rooms,
                open: (chat) => unawaited(_choose(chat)),
                enter: enter,
                ask: _fresh,
              ),
            ),
            if (room != null)
              Pane(
                ValueKey(switch (room) {
                  BookRoom(:final id) => ('book', id),
                  ProjectRoom(:final project) => ('project', project.id),
                }),
                RoomPage(
                  rooms,
                  room,
                  open: (chat) => unawaited(_choose(chat)),
                  back: _leave,
                  study: widget.study,
                ),
              ),
            Pane(
              const ValueKey('talk'),
              parked: widget.history,
              ChatArrival(
                chat: rooms.arriving,
                root: room == null,
                child: widget.talk(
                  room == null ? null : () => widget.toggleHistory(true),
                ),
              ),
            ),
          ],
          leave: () => widget.history ? _leave() : widget.toggleHistory(true),
          left: _rested,
          enter: widget.history && rooms.canReturn ? _back : null,
          pulled: _pulled,
          bleed: PhoneChrome.backgroundOf(context),
        ),
      );
    },
  );
}
