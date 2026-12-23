import 'package:material_ui/material_ui.dart';

import '../../domain/chat_shelf.dart';
import '../../kit.dart';
import '../../ui/pane_stack.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'actions.dart';
import 'cover.dart';
import 'line.dart';
import 'rooms.dart';
import 'words.dart';

class RoomCover extends StatelessWidget {
  const RoomCover(this.child, this.id, {this.lands = false, super.key});
  final bool lands;
  final Widget child;
  final String id;

  @override
  Widget build(BuildContext context) =>
      SharedPiece(('cover', id), lands: lands, child: child);
}

class ChatGroupView extends StatelessWidget {
  const ChatGroupView(
    this.rooms,
    this.group, {
    required this.now,
    required this.first,
    required this.opened,
    required this.open,
    required this.enter,
    super.key,
  });
  final ChatRooms rooms;
  final ChatGroup group;
  final DateTime now;
  final bool first;
  final ValueNotifier<Object?> opened;
  final ValueChanged<SavedChat> open;
  final ValueChanged<ChatRoom> enter;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final large = MediaQuery.textScalerOf(context).scale(17) > 23;
    final wide = MediaQuery.sizeOf(context).width;
    final book = group.book;
    final room = book == null ? null : BookRoom(book, group.books.first.title);
    final width = large
        ? 76.0
        : first
        ? (wide * .31).clamp(104.0, 128.0)
        : (wide * .22).clamp(76.0, 92.0);
    final many = group.chats.length;
    final shown = first && !large ? 2 : 3;
    final session = rooms.desk.session;
    final go = room == null ? () => open(group.chats.first) : () => enter(room);
    final alone = group.books.isEmpty;
    Widget line(SavedChat chat, int i) => ChatActions(
      rooms,
      chat,
      key: ValueKey(chat.id),
      open: () => open(chat),
      opened: opened,
      tucked: !alone && !large,
      label: ChatLine.label(context, chat, now),
      child: Padding(
        padding: EdgeInsets.symmetric(vertical: first && i == 0 ? 4 : 6),
        child: ChatLine(
          chat,
          now,
          leading: first && i == 0,
          timed: alone || i > 0,
          snug: !alone && !large,
        ),
      ),
    );
    final caption = Press(
      bookLine(context, group.books),
      go,
      Padding(
        padding: EdgeInsets.only(bottom: first ? 4 : 2),
        child: Row(
          children: [
            Expanded(
              child: Row(
                children: [
                  Flexible(
                    child: text(
                      bookLine(context, group.books),
                      14,
                      color: Tones.of(context).coverCaption,
                      tracking: -.1,
                      lines: 1,
                    ),
                  ),
                  if (room != null) ...[
                    gap(3),
                    WpGlyph(
                      Icons.chevron_right,
                      size: MediaQuery.textScalerOf(
                        context,
                      ).scale(13).clamp(13, 21),
                      color: Tones.of(context).coverCaption,
                    ),
                  ],
                ],
              ),
            ),
            if (!large) ...[
              gap(10),
              text(
                chatTime(context, group.chats.first.at, now),
                14,
                color: muted,
                tracking: -.05,
                lines: 1,
              ),
            ],
          ],
        ),
      ),
      grow: false,
      radius: 8,
    );
    final lines = [
      for (final (i, chat) in group.chats.take(shown).indexed) line(chat, i),
      if (many > shown && room != null)
        Press(
          w.aiChatsMore(many - shown),
          go,
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 8),
            child: text(
              w.aiChatsMore(many - shown),
              16,
              color: Tones.of(context).accent,
              weight: FontWeight.w500,
            ),
          ),
          grow: false,
          radius: 8,
        ),
    ];
    if (alone) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: lines,
      );
    }
    final cover = Press(
      w.aiChatsAbout(bookLine(context, group.books)),
      go,
      book == null
          ? CoverFan(session, group.books, width)
          : RoomCover(ChatCover(session, group.books.first, width), book),
      grow: false,
      radius: 8,
    );
    if (large) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: 10,
        children: [
          Row(
            spacing: 14,
            children: [
              cover,
              Expanded(child: caption),
            ],
          ),
          Column(children: lines),
        ],
      );
    }
    return Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: first ? 20 : 18,
      children: [
        cover,
        Expanded(
          child: ConstrainedBox(
            constraints: BoxConstraints(minHeight: width * jacket),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              mainAxisAlignment: first
                  ? MainAxisAlignment.center
                  : MainAxisAlignment.start,
              children: [caption, ...lines],
            ),
          ),
        ),
      ],
    );
  }
}
