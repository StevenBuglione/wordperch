import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/chat_shelf.dart';
import '../../kit.dart';
import '../../ui/pane_stack.dart';
import '../../ui/riding_title.dart';
import '../i18n/language.dart';
import '../page_top.dart';
import 'dock_line.dart';
import 'first_chat.dart';
import 'group.dart';
import 'heading.dart';
import 'light.dart';
import 'rooms.dart';
import 'search.dart';
import 'undo.dart';
import 'waiting.dart';
import 'words.dart';

class ChatsPage extends StatefulWidget {
  const ChatsPage(
    this.rooms, {
    required this.open,
    required this.enter,
    required this.ask,
    super.key,
  });
  final ChatRooms rooms;
  final ValueChanged<SavedChat> open;
  final ValueChanged<ChatRoom> enter;
  final VoidCallback ask;

  @override
  State<ChatsPage> createState() => ChatsPageState();
}

class ChatsPageState extends State<ChatsPage> {
  static const roomyGroups = 3;
  final scroll = ScrollController();
  final opened = ValueNotifier<Object?>(null);
  final spread = <String>{};
  late final search = ChatSearch(widget.rooms);
  ChatRooms get rooms => widget.rooms;

  void _shut() => opened.value = null;

  @override
  void initState() {
    super.initState();
    rooms.desk.writing.addListener(_shut);
  }

  @override
  void dispose() {
    rooms.desk.writing.removeListener(_shut);
    scroll.dispose();
    opened.dispose();
    search.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([rooms, search]),
    builder: (context, _) {
      final now = DateTime.now();
      final chats = rooms.chats;
      final groups = chats == null
          ? const <ChatGroup>[]
          : chatGroupsByBook(chats);
      final session = rooms.desk.session;
      final empty = chats != null && chats.isEmpty;
      return RidingTitles(
        child: Stack(
          fit: StackFit.expand,
          clipBehavior: Clip.none,
          children: [
            ChatsLight(session, [
              for (final group in groups.take(4)) ?group.books.firstOrNull?.id,
              ?session.readingSpot.value?.book.id,
            ]),
            if (empty)
              FirstChat(rooms, scroll, ask: widget.ask)
            else
              NotificationListener<ScrollStartNotification>(
                onNotification: (_) {
                  opened.value = null;
                  return false;
                },
                child: ReachTop(
                  (context, status) => RefreshIndicator.adaptive(
                    edgeOffset: 60 + status,
                    onRefresh: rooms.load,
                    child: CustomScrollView(
                      controller: scroll,
                      clipBehavior: Clip.none,
                      keyboardDismissBehavior:
                          ScrollViewKeyboardDismissBehavior.onDrag,
                      physics: const AlwaysScrollableScrollPhysics(
                        parent: BouncingScrollPhysics(),
                      ),
                      slivers: [
                        SliverToBoxAdapter(
                          child: SizedBox(height: 76 + status),
                        ),
                        if (chats == null)
                          rooms.problem == null
                              ? const WaitingChats()
                              : _problem(context)
                        else if (search.open && search.words.isNotEmpty)
                          FoundChats(
                            rooms,
                            search,
                            now: now,
                            opened: opened,
                            open: widget.open,
                          )
                        else ...[
                          if (rooms.offline) _offline(context),
                          ..._shelves(context, groups, now),
                        ],
                        SliverToBoxAdapter(
                          child: DockRoom(
                            (_, top) => SizedBox(height: top + DockRoom.rest),
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
              ),
            Positioned(
              top: 6,
              left: 20,
              right: 20,
              child: ChatSearchBar(
                search,
                enabled: !empty,
                fresh: widget.ask,
                title: SharedPiece(
                  'chats',
                  size: 36,
                  flight: (context, t, _, _) => FittedBox(
                    alignment: AlignmentDirectional.centerStart,
                    fit: BoxFit.scaleDown,
                    child: Opacity(
                      opacity: (1 - t * 1.5).clamp(0.0, 1.0),
                      child: PhoneTitle(
                        context.words.appTabChats,
                        landscape: false,
                      ),
                    ),
                  ),
                  child: PhoneTitle(
                    context.words.appTabChats,
                    landscape: false,
                  ),
                ),
              ),
            ),
            UndoBar(rooms),
          ],
        ),
      );
    },
  );

  Iterable<Widget> _shelves(
    BuildContext context,
    List<ChatGroup> groups,
    DateTime now,
  ) sync* {
    final spans = groupSpans(groups, now);
    final leadingBook = groups.where((g) => g.books.isNotEmpty).firstOrNull;
    for (final span in spans) {
      if (span.month case final month?) {
        yield SliverToBoxAdapter(
          child: Padding(
            padding: const EdgeInsets.fromLTRB(20, 14, 20, 18),
            child: ChatHeading(monthTitle(context, month, now)),
          ),
        );
      }
      yield SliverList.builder(
        itemCount: span.groups.length,
        findChildIndexCallback: (key) {
          final at = span.groups.indexWhere((g) => ValueKey(_name(g)) == key);
          return at < 0 ? null : at;
        },
        itemBuilder: (context, i) => Padding(
          key: ValueKey(_name(span.groups[i])),
          padding: const EdgeInsets.fromLTRB(20, 0, 20, 28),
          child: ChatGroupView(
            rooms,
            span.groups[i],
            now: now,
            first:
                identical(span.groups[i], groups.first) ||
                identical(span.groups[i], leadingBook),
            roomy: groups.length <= roomyGroups,
            opened: opened,
            open: widget.open,
            enter: widget.enter,
            spread: spread.contains(_name(span.groups[i])),
            spreadOut: () => setState(() => spread.add(_name(span.groups[i]))),
          ),
        ),
      );
    }
  }

  static String _name(ChatGroup group) =>
      group.books.map((b) => b.id ?? b.title).join('\n');

  Widget _offline(BuildContext context) => SliverToBoxAdapter(
    child: Padding(
      padding: const EdgeInsets.fromLTRB(20, 0, 20, 20),
      child: text(
        context.words.aiChatsOffline,
        15,
        color: Tones.of(context).coverCaption,
      ),
    ),
  );

  Widget _problem(BuildContext context) => SliverFillRemaining(
    hasScrollBody: false,
    child: Padding(
      padding: const EdgeInsets.fromLTRB(36, 0, 36, 90),
      child: Column(
        mainAxisAlignment: MainAxisAlignment.center,
        spacing: 14,
        children: [
          text(
            rooms.offline ? context.words.aiChatsOfflineEmpty : rooms.problem!,
            18,
            align: TextAlign.center,
            color: Tones.of(context).coverCaption,
            phone: PhoneText.body,
          ),
          Press(
            context.words.commonTryAgain,
            () => unawaited(rooms.load()),
            Padding(
              padding: const EdgeInsets.all(12),
              child: text(
                context.words.commonTryAgain,
                17,
                weight: FontWeight.w600,
                color: Tones.of(context).accent,
              ),
            ),
            grow: false,
          ),
        ],
      ),
    ),
  );
}
