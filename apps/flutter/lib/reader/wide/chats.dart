import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/chat_shelf.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/wp_glyph.dart';
import '../chats/actions.dart';
import '../chats/cover.dart';
import '../chats/light.dart';
import '../chats/line.dart';
import '../chats/projects.dart';
import '../chats/rooms.dart';
import '../chats/search.dart';
import '../chats/undo.dart';
import '../chats/words.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../page_top.dart';
import '../phone_chrome.dart';
import 'beside.dart';
import 'find_field.dart';

class WideChats extends StatefulWidget {
  const WideChats(
    this.rooms, {
    required this.open,
    required this.enter,
    required this.fresh,
    required this.page,
    super.key,
  });
  final ChatRooms rooms;
  final ValueChanged<SavedChat> open;
  final ValueChanged<ChatRoom> enter;
  final VoidCallback fresh;
  final Widget page;

  static const _least = 1000.0;

  static bool _holds(double width, double letters) =>
      width >= _least * letters.clamp(1, 2);

  static bool fits(BuildContext context) =>
      displayOf(context).roomy &&
      _holds(
        MediaQuery.sizeOf(context).width,
        MediaQuery.textScalerOf(context).scale(17) / 17,
      );

  static ({double start, double width}) seat(double width, double letters) =>
      _holds(width, letters)
      ? ListBeside.seat(width, letters)
      : (start: 0, width: width);

  @override
  State<WideChats> createState() => _WideChatsState();
}

class _WideChatsState extends State<WideChats> {
  static const _few = 4;
  late final search = ChatSearch(rooms);
  final opened = ValueNotifier<Object?>(null);
  final spread = <String>{};
  ChatRooms get rooms => widget.rooms;

  @override
  void dispose() {
    search.dispose();
    opened.dispose();
    super.dispose();
  }

  String? get _chosen => rooms.room != null
      ? null
      : rooms.arriving?.id ?? rooms.desk.chat.thread?['id'] as String?;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([rooms, rooms.desk, search]),
    builder: (context, _) => ListBeside(
      behind: ChatsLight(rooms.desk.session, [?_book]),
      list: Builder(builder: _list),
      page: widget.page,
    ),
  );

  String? get _book =>
      rooms.room?.books.firstOrNull?.id ??
      rooms.chats
          ?.where((chat) => chat.id == _chosen)
          .firstOrNull
          ?.books
          .firstOrNull
          ?.id;

  Widget _list(BuildContext context) {
    final w = context.words;
    final now = DateTime.now();
    final chats = rooms.chats ?? const <SavedChat>[];
    final looking = search.words.isNotEmpty;
    return Stack(
      fit: StackFit.expand,
      clipBehavior: Clip.none,
      children: [
        ReachTop(
          heading: ListName(w.appTabChats),
          held: Padding(
            padding: const EdgeInsets.fromLTRB(UiEdge.page, 4, UiEdge.page, 6),
            child: Row(
              spacing: 8,
              children: [
                Expanded(
                  child: FindField(
                    w.aiChatsSearch,
                    field: search.field,
                    focus: search.focus,
                    changed: (words) {
                      if (words.isNotEmpty && !search.open) search.start();
                    },
                  ),
                ),
                GlassSurface(
                  child: circle(
                    w.composerFresh,
                    Icons.edit_square,
                    widget.fresh,
                    flat: true,
                  ),
                ),
              ],
            ),
          ),
          (context, status) => ListView(
            key: const PageStorageKey('wide chats'),
            clipBehavior: Clip.none,
            padding: EdgeInsets.only(
              top: status + 4,
              bottom: PhoneChrome.clearanceOf(context) + 24,
            ),
            children: [
              if (looking)
                for (final chat in search.found) _line(context, chat, now)
              else ...[
                ..._projects(context),
                for (final group in chatGroupsByBook(chats))
                  ..._group(context, group, now),
              ],
            ],
          ),
        ),
        UndoBar(rooms),
      ],
    );
  }

  Future<void> _make(BuildContext context) async {
    final made = await newProject(context, rooms);
    if (made != null) widget.enter(ProjectRoom(made));
  }

  List<Widget> _projects(BuildContext context) {
    final projects = rooms.projects;
    if (projects == null) return const [];
    final w = context.words;
    final tone = Tones.of(context);
    final inside = rooms.chats
        ?.where((chat) => chat.id == _chosen)
        .firstOrNull
        ?.project;
    if (projects.isEmpty) {
      return [
        const SizedBox(height: 14),
        ListLine(
          w.aiProjectNew,
          leading: SizedBox(
            width: 28,
            child: WpGlyph(Icons.add, size: 20, color: tone.accent),
          ),
          run: () => unawaited(_make(context)),
        ),
      ];
    }
    return [
      ListTop(
        w.aiProjects,
        trailing: Press(
          w.aiProjectNew,
          () => unawaited(_make(context)),
          Padding(
            padding: const EdgeInsetsDirectional.fromSTEB(12, 8, 0, 8),
            child: WpGlyph(Icons.add, size: 20, color: tone.accent),
          ),
          grow: false,
          radius: UiCorner.cell,
        ),
      ),
      for (final project in projects)
        ListLine(
          project.name,
          key: ValueKey('project ${project.id}'),
          detail: project.chats == 0
              ? null
              : w.aiProjectChats(project.chats, project.chats),
          leading: ProjectCovers(rooms, project, 28),
          trailing: WpGlyph(
            Icons.chevron_right,
            size: 15,
            color: tone.coverCaption,
          ),
          chosen: switch (rooms.room) {
            final room? => room.key == ProjectRoom(project).key,
            _ => inside == project.id,
          },
          run: () => widget.enter(ProjectRoom(project)),
        ),
    ];
  }

  List<Widget> _group(BuildContext context, ChatGroup group, DateTime now) {
    final w = context.words;
    final name = group.books.map((book) => book.id ?? book.title).join('\n');
    final all = spread.contains(name);
    final shown = all ? group.chats : group.chats.take(_few).toList();
    final book = group.book;
    final room = book == null ? null : BookRoom(book, group.books.first.title);
    return [
      const SizedBox(height: 14),
      if (group.books.isEmpty)
        ListTop(w.chatsAboutNoBook)
      else if (room == null)
        ListTop(bookLine(context, group.books))
      else
        ListLine(
          room.title,
          leading: ChatCover(rooms.desk.session, group.books.first, 28),
          trailing: WpGlyph(
            Icons.chevron_right,
            size: 15,
            color: Tones.of(context).coverCaption,
          ),
          chosen: rooms.room?.key == room.key,
          run: () => widget.enter(room),
        ),
      for (final chat in shown) _line(context, chat, now),
      if (shown.length < group.chats.length)
        Press(
          w.aiChatsMore(group.chats.length - shown.length),
          () => setState(() => spread.add(name)),
          Padding(
            padding: const EdgeInsets.symmetric(
              horizontal: UiEdge.page,
              vertical: 8,
            ),
            child: text(
              w.aiChatsMore(group.chats.length - shown.length),
              PhoneText.second.size,
              color: Tones.of(context).coverCaption,
              weight: FontWeight.w500,
            ),
          ),
          radius: UiCorner.cell,
          grow: false,
        ),
    ];
  }

  Widget _line(BuildContext context, SavedChat chat, DateTime now) {
    final chosen = chat.id == _chosen;
    return Padding(
      key: ValueKey(chat.id),
      padding: const EdgeInsets.symmetric(
        horizontal: UiEdge.page - ListLine.inset,
      ),
      child: Semantics(
        selected: chosen,
        child: ChatActions(
          rooms,
          chat,
          open: () => widget.open(chat),
          opened: opened,
          label: ChatLine.label(context, chat, now),
          child: DecoratedBox(
            decoration: BoxDecoration(
              color: chosen
                  ? Tones.of(context).ink.withValues(alpha: .11)
                  : null,
              borderRadius: BorderRadius.circular(UiCorner.cell),
            ),
            child: Padding(
              padding: const EdgeInsets.symmetric(
                horizontal: ListLine.inset,
                vertical: 8,
              ),
              child: _words(context, chat, now),
            ),
          ),
        ),
      ),
    );
  }

  Widget _words(BuildContext context, SavedChat chat, DateTime now) {
    final w = context.words;
    final tone = Tones.of(context);
    final (said, tint) = switch (chat) {
      SavedChat(live: true) => (w.aiChatsWriting, tone.accent),
      SavedChat(:final draft?) => ('${w.aiChatsDraft}: $draft', tone.accent),
      _ => (chatSaid(context, chat) ?? '', tone.coverCaption),
    };
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 1,
      children: [
        Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 6,
          children: [
            if (chat.unread)
              Padding(
                padding: const EdgeInsets.only(top: 7),
                child: SizedBox.square(
                  dimension: 8,
                  child: DecoratedBox(
                    decoration: BoxDecoration(
                      color: tone.accent,
                      shape: BoxShape.circle,
                    ),
                  ),
                ),
              ),
            Expanded(
              child: text(
                chatName(context, chat),
                PhoneText.body.size,
                weight: FontWeight.w600,
                tracking: -.35,
                height: 1.22,
                lines: 2,
              ),
            ),
            if (chat.pinned)
              Padding(
                padding: const EdgeInsets.only(top: 4),
                child: WpGlyph(
                  Icons.push_pin,
                  size: 13,
                  color: tone.coverCaption,
                ),
              ),
            Padding(
              padding: const EdgeInsets.only(top: 2),
              child: text(
                chatTime(context, chat.at, now),
                PhoneText.note.size,
                color: tone.coverCaption,
              ),
            ),
          ],
        ),
        if (said.isNotEmpty)
          text(
            gist(said),
            PhoneText.second.size,
            color: tint,
            tracking: -.2,
            height: 1.3,
            lines: 2,
          ),
      ],
    );
  }
}
