import 'dart:async';

import 'package:flutter/semantics.dart';
import 'package:material_ui/material_ui.dart';

import '../../domain/chat_shelf.dart';
import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/haptics.dart';
import '../../ui/lifted_menu.dart';
import '../../ui/swipe_row.dart';
import '../i18n/language.dart';
import 'ask_words.dart';
import 'projects.dart';
import 'rooms.dart';

enum ChatChange { pin, unread, rename, move, out, delete }

class ChatActions extends StatelessWidget {
  const ChatActions(
    this.rooms,
    this.chat, {
    required this.open,
    required this.opened,
    required this.label,
    required this.child,
    this.tucked = false,
    super.key,
  });
  final ChatRooms rooms;
  final SavedChat chat;
  final VoidCallback open;
  final ValueNotifier<Object?> opened;
  final String label;
  final bool tucked;
  final Widget child;

  bool get movable =>
      rooms.projects != null &&
      const {'ask', 'explain'}.contains(chat.row['mode']);

  void run(BuildContext context, ChatChange change) {
    switch (change) {
      case ChatChange.pin:
        Haptics.set();
        unawaited(rooms.pin(chat));
      case ChatChange.unread:
        rooms.mark(chat.id, unread: !chat.unread);
      case ChatChange.rename:
        unawaited(rename(context));
      case ChatChange.move:
        unawaited(moveChat(context, rooms, chat));
      case ChatChange.out:
        unawaited(placeChat(context, rooms, chat, null));
      case ChatChange.delete:
        Haptics.set();
        rooms.remove(chat);
    }
  }

  Future<void> menu(BuildContext context) async {
    final w = context.words;
    final choice = await showLiftedMenu<ChatChange>(
      context,
      dismiss: w.commonClose,
      width: 250,
      lifted: child,
      items: [
        if (!chat.begun) ...[
          GlassMenuItem(
            ChatChange.pin,
            chat.pinned ? w.aiUnpin : w.aiChatsPinShort,
            chat.pinned ? Icons.push_pin : Icons.push_pin_outlined,
          ),
          GlassMenuItem(
            ChatChange.unread,
            chat.unread ? w.aiChatsMarkRead : w.aiChatsMarkUnread,
            chat.unread
                ? Icons.mark_chat_read_outlined
                : Icons.mark_chat_unread_outlined,
          ),
          GlassMenuItem(
            ChatChange.rename,
            w.aiChatsRename,
            Icons.edit_outlined,
          ),
          if (movable)
            GlassMenuItem(
              ChatChange.move,
              w.aiProjectMove,
              Icons.drive_file_move_outline,
            ),
          if (chat.project != null)
            GlassMenuItem(
              ChatChange.out,
              w.aiProjectOut,
              Icons.drive_file_move_rtl_outlined,
            ),
          null,
        ],
        GlassMenuItem(
          ChatChange.delete,
          w.adminDelete,
          Icons.delete_outline,
          destructive: true,
        ),
      ],
    );
    if (choice != null && context.mounted) run(context, choice);
  }

  Future<void> rename(BuildContext context) async {
    final w = context.words;
    final title = await askForWords(
      context,
      title: w.aiChatsRenameTitle,
      words: chat.title,
      limit: 80,
    );
    if (title != null && title != chat.title) {
      await rooms.rename(chat, title);
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final names = {
      if (!chat.begun) ...{
        ChatChange.pin: chat.pinned ? w.aiUnpin : w.aiChatsPinShort,
        ChatChange.unread: chat.unread
            ? w.aiChatsMarkRead
            : w.aiChatsMarkUnread,
        ChatChange.rename: w.aiChatsRename,
        if (movable) ChatChange.move: w.aiProjectMove,
        if (chat.project != null) ChatChange.out: w.aiProjectOut,
      },
      ChatChange.delete: w.adminDelete,
    };
    return Semantics(
      customSemanticsActions: {
        for (final entry in names.entries)
          CustomSemanticsAction(label: entry.value): () =>
              run(context, entry.key),
      },
      child: SwipeRow(
        opened: opened,
        tucked: tucked,
        actions: [
          if (!chat.begun)
            (
              label: names[ChatChange.pin]!,
              icon: chat.pinned ? Icons.push_pin : Icons.push_pin_outlined,
              color: const Color(0xff6f7683),
              run: () => run(context, ChatChange.pin),
            ),
          (
            label: names[ChatChange.delete]!,
            icon: Icons.delete_outline,
            color: const Color(0xffe0393e),
            run: () => run(context, ChatChange.delete),
          ),
        ],
        child: Builder(
          builder: (anchor) => Press(
            label,
            open,
            child,
            onLongPress: () => unawaited(menu(anchor)),
            grow: false,
            radius: 12,
          ),
        ),
      ),
    );
  }
}
