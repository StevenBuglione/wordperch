import 'package:material_ui/material_ui.dart';

import '../../domain/chat_shelf.dart';
import '../../kit.dart';
import '../../ui/pane_stack.dart';
import '../../ui/worded_end.dart';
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
    required this.roomy,
    required this.opened,
    required this.open,
    required this.enter,
    required this.spread,
    required this.spreadOut,
    super.key,
  });
  final bool spread;
  final VoidCallback spreadOut;
  final ChatRooms rooms;
  final ChatGroup group;
  final DateTime now;
  final bool first, roomy;
  final ValueNotifier<Object?> opened;
  final ValueChanged<SavedChat> open;
  final ValueChanged<ChatRoom> enter;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final large = largeWords(context);
    final wide = MediaQuery.sizeOf(context).width;
    final book = group.book;
    final room = book == null ? null : BookRoom(book, group.books.first.title);
    final width = large
        ? 76.0
        : first
        ? (wide * .31).clamp(104.0, 128.0)
        : (wide * .25).clamp(84.0, 104.0);
    final alone = group.books.isEmpty;
    final face = group.showing(
      alone
          ? 3
          : roomy
          ? 2
          : 0,
    );
    final lead = face.lead;
    final shown = 1 + face.next.length + face.pinned.length;
    final rest = rooms.more(room, held: shown + face.rest, shown: shown);
    final session = rooms.desk.session;
    final go = room == null ? () => open(lead) : () => enter(room);
    Widget actions(SavedChat chat, Widget child) => ChatActions(
      rooms,
      chat,
      key: ValueKey(chat.id),
      open: () => open(chat),
      opened: opened,
      tucked: !alone && !large,
      label: ChatLine.label(context, chat, now),
      child: child,
    );
    Widget line(SavedChat chat, {bool leading = false, int lines = 3}) =>
        actions(
          chat,
          Padding(
            padding: EdgeInsets.symmetric(
              vertical: alone
                  ? 7
                  : leading
                  ? 4
                  : 5,
            ),
            child: ChatLine(
              chat,
              now,
              leading: leading,
              timed: alone || !identical(chat, lead),
              snug: !alone && !large,
              lines: lines,
            ),
          ),
        );
    final caption = alone
        ? Semantics(
            header: true,
            child: Padding(
              padding: EdgeInsets.only(bottom: first ? 4 : 2),
              child: text(
                w.chatsAboutNoBook,
                14,
                color: Tones.of(context).coverCaption,
                tracking: -.1,
                lines: 1,
                phone: PhoneText.note,
              ),
            ),
          )
        : Press(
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
                            lines: stacksRows(context) ? 2 : 1,
                            phone: PhoneText.note,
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
                      chatTime(context, lead.at, now),
                      14,
                      color: muted,
                      tracking: -.05,
                      lines: 1,
                      phone: PhoneText.note,
                    ),
                  ],
                ],
              ),
            ),
            grow: false,
            radius: 8,
          );
    final more = [
      w.aiChatsMore(rest),
      if (face.drafts > 0) w.aiChatsMoreDrafts(face.drafts, face.drafts),
      if (face.unread > 0) w.aiChatsMoreUnread(face.unread, face.unread),
    ];
    final lines = [
      line(lead, leading: first, lines: roomy && face.next.isNotEmpty ? 2 : 3),
      if (spread)
        for (final chat in group.chats)
          if (!identical(chat, lead)) line(chat, lines: alone ? 2 : 3),
      if (!spread) ...[
        for (final chat in face.next) line(chat, lines: alone ? 2 : 1),
        for (final chat in face.pinned)
          actions(
            chat,
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 7),
              child: PinnedLine(chat),
            ),
          ),
        if (rest > 0)
          Press(
            more.join(', '),
            room == null ? spreadOut : go,
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 7),
              child: Text.rich(
                TextSpan(
                  text: more.first,
                  children: [
                    for (final part in more.skip(1))
                      TextSpan(
                        text: ' · $part',
                        style: TextStyle(color: Tones.of(context).accent),
                      ),
                  ],
                ),
                style: type(
                  15,
                  color: Tones.of(context).coverCaption,
                  weight: FontWeight.w500,
                  tracking: -.15,
                ),
              ),
            ),
            grow: false,
            radius: 8,
          ),
      ],
    ];
    if (alone) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [caption, ...lines],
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
          Column(crossAxisAlignment: CrossAxisAlignment.start, children: lines),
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
