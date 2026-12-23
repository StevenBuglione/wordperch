import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/chat_attachment.dart';
import '../../domain/chat_memory.dart';
import '../../domain/chat_shelf.dart';
import '../../kit.dart';
import '../../ui/scroll_value.dart';
import '../../ui/wp_glyph.dart';
import '../composer/header_fade.dart';
import '../composer/panels.dart' show pickHighlight;
import '../i18n/language.dart';
import '../phone_chrome.dart';
import 'actions.dart';
import 'cards.dart';
import 'cover.dart';
import 'dock_edge.dart';
import 'group.dart';
import 'heading.dart';
import 'known.dart';
import 'light.dart';
import 'line.dart';
import 'memory.dart';
import 'rooms.dart';
import 'search.dart';
import 'undo.dart';

class RoomPage extends StatefulWidget {
  const RoomPage(
    this.rooms,
    this.room, {
    required this.open,
    required this.back,
    super.key,
  });
  final ChatRooms rooms;
  final ChatRoom room;
  final ValueChanged<SavedChat> open;
  final VoidCallback back;

  @override
  State<RoomPage> createState() => RoomPageState();
}

class RoomPageState extends State<RoomPage> {
  final scroll = ScrollController();
  final opened = ValueNotifier<Object?>(null);
  BookSpaces? spaces;
  BookSpace? space;
  bool all = false;
  String? placed;
  static const few = 5;
  ChatRooms get rooms => widget.rooms;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final next = SpaceScope.of(context);
    if (next == spaces) return;
    spaces?.removeListener(_recall);
    spaces = next?..addListener(_recall);
    _recall();
  }

  void _recall() => unawaited(_load());

  Future<void> _review() async {
    if (widget.room case BookRoom(:final id)) {
      await reviewBook(context, rooms.desk.session, id);
      await _load();
    }
  }

  Future<void> _load() async {
    if (widget.room case BookRoom(:final id)) {
      try {
        final found = await spaces?.read(id);
        if (mounted) setState(() => space = found);
      } on Object catch (_) {}
    }
  }

  bool get ai => space?.ai ?? true;

  List<KnownLine> get known => switch (widget.room) {
    BookRoom() => space?.known ?? const [],
    ProjectRoom(:final project) => project.known,
  };

  @override
  void dispose() {
    spaces?.removeListener(_recall);
    scroll.dispose();
    opened.dispose();
    super.dispose();
  }

  List<SavedChat> get chats => [
    for (final chat in rooms.chatsIn(widget.room) ?? const <SavedChat>[])
      if (switch (widget.room) {
        BookRoom(:final id) => chat.about(id),
        ProjectRoom(:final project) => project.holds(chat),
      })
        chat,
  ];

  List<ChatVolume> get books => switch (widget.room) {
    BookRoom(:final id, :final title) => [(id: id, title: title)],
    ProjectRoom(:final project) => project.books,
  };

  String get name => switch (widget.room) {
    BookRoom(:final title) => title,
    ProjectRoom(:final project) => project.name,
  };

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([rooms, rooms.desk]),
    builder: (context, _) {
      final session = rooms.desk.session;
      final edge = PhoneChrome.backgroundOf(context);
      final now = DateTime.now();
      final chats = this.chats;
      final known = this.known;
      return Stack(
        fit: StackFit.expand,
        clipBehavior: Clip.none,
        children: [
          RoomLight(session, books.firstOrNull?.id, reach: .62),
          NotificationListener<ScrollStartNotification>(
            onNotification: (_) {
              opened.value = null;
              return false;
            },
            child: CustomScrollView(
              controller: scroll,
              clipBehavior: Clip.none,
              physics: const AlwaysScrollableScrollPhysics(
                parent: BouncingScrollPhysics(),
              ),
              keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
              slivers: [
                SliverToBoxAdapter(child: _subject(context)),
                if (widget.room is BookRoom)
                  SliverToBoxAdapter(child: _tools(context)),
                if (known.isNotEmpty)
                  SliverToBoxAdapter(
                    child: KnownPassage(known, showWhatIsKnown),
                  ),
                if (!ai)
                  const SliverToBoxAdapter()
                else if (chats.isEmpty && rooms.chats != null)
                  SliverToBoxAdapter(child: _none(context))
                else
                  ..._list(context, chats, now),
                if (space case final found? when found.kept.isNotEmpty)
                  SliverToBoxAdapter(child: _marks(context, found)),
                SliverToBoxAdapter(
                  child: DockRoom(
                    (_, top) => SizedBox(height: top + DockEdge.rest),
                  ),
                ),
              ],
            ),
          ),
          Positioned(
            top: -edge.top,
            left: 0,
            right: 0,
            height: edge.top + 84,
            child: ScrollValue<double>(
              source: scroll,
              read: () => scroll.positions.length == 1
                  ? (scroll.offset / 44).clamp(0.0, 1.0)
                  : 0,
              builder: (context, strength, _) => Opacity(
                opacity: strength,
                child: HeaderFade(Tones.of(context).navigationCanvas),
              ),
            ),
          ),
          Positioned(top: 6, left: 20, right: 20, child: _bar(context)),
          const DockEdge(),
          UndoBar(rooms),
        ],
      );
    },
  );

  void showWhatIsKnown() => unawaited(
    showKnown(
      context,
      spaces,
      known,
      book: switch (widget.room) {
        BookRoom(:final id) => id,
        ProjectRoom() => null,
      },
      later: (space?.laterKnown ?? 0) > 0,
      open: _source,
    ),
  );

  void _source(String chat) {
    final found = rooms.chats?.where((c) => c.id == chat).firstOrNull;
    if (found != null) widget.open(found);
  }

  Widget _bar(BuildContext context) => SizedBox(
    height: 48,
    child: Row(
      children: [
        GlassSurface(
          child: circle(
            context.words.appTabChats,
            Icons.arrow_back_ios_new,
            widget.back,
            flat: true,
            size: 46,
          ),
        ),
        Expanded(
          child: ScrollValue<bool>(
            source: scroll,
            read: () => scroll.positions.length == 1 && scroll.offset > 218,
            builder: (context, past, _) => ExcludeSemantics(
              child: AnimatedOpacity(
                opacity: past ? 1 : 0,
                duration: motion(context, 200),
                child: Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 12),
                  child: BarTitle(
                    text(
                      name,
                      17,
                      weight: FontWeight.w600,
                      tracking: -.3,
                      lines: 1,
                      align: TextAlign.center,
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
        const SizedBox(width: 46),
      ],
    ),
  );

  Widget _subject(BuildContext context) {
    final session = rooms.desk.session;
    final goal = switch (widget.room) {
      ProjectRoom(:final project) => project.goal,
      _ => null,
    };
    final large = MediaQuery.textScalerOf(context).scale(17) > 26;
    final width = large ? 96.0 : 134.0;
    return Padding(
      padding: const EdgeInsets.fromLTRB(28, 26, 28, 0),
      child: Column(
        children: [
          RoomCover(
            books.length == 1
                ? ChatCover(session, books.first, width)
                : CoverSpread(session, books, width * .9),
            switch (widget.room) {
              BookRoom(:final id) => id,
              ProjectRoom(:final project) => project.id,
            },
            lands: true,
          ),
          gap(20),
          Semantics(
            header: true,
            child: text(
              name,
              25,
              weight: FontWeight.w700,
              tracking: -.6,
              height: 1.16,
              lines: 3,
              align: TextAlign.center,
            ),
          ),
          if (goal ?? _place(context) case final line?) ...[
            gap(5),
            text(
              line,
              16,
              color: Tones.of(context).coverCaption,
              align: TextAlign.center,
            ),
          ],
        ],
      ),
    );
  }

  String? _place(BuildContext context) {
    final book = rooms.desk.chat.book;
    final here = switch (widget.room) {
      BookRoom(:final id) => id,
      ProjectRoom() => null,
    };
    if (book == null || book.id != here) return placed;
    if (book.percent <= 0) return placed = null;
    final spot = rooms.desk.session.readingSpot.value;
    final chapter =
        rooms.desk.chapter ?? (spot?.book.id == here ? spot?.chapter : null);
    final w = context.words;
    return placed = [
      if (chapter != null) w.aiBookChapter(chapter),
      w.libraryPercentRead(book.percent.round()),
    ].join(' · ');
  }

  void _quote(KeptPassage mark) {
    rooms.desk.attach(
      ChatAttachment(
        kind: AttachmentKind.highlight,
        title: ChatAttachment.excerpt(mark.quote),
        body: ChatAttachment.clip(mark.quote, ChatAttachment.quoteLimit),
        book: (widget.room as BookRoom).id,
        chapter: mark.chapter,
      ),
    );
    rooms.desk.focus.requestFocus();
  }

  Widget _marks(BuildContext context, BookSpace found) => Padding(
    padding: const EdgeInsets.fromLTRB(20, 26, 20, 0),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        ChatHeading(
          context.words.aiBookMarks,
          open: () => unawaited(
            pickHighlight(context, rooms.desk, (widget.room as BookRoom).id),
          ),
        ),
        for (final mark in found.kept.take(3))
          Press(
            mark.quote,
            () => _quote(mark),
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 11),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 4,
                children: [
                  text(mark.quote, 18, book: true, height: 1.36, lines: 3),
                  if (mark.note.isNotEmpty)
                    text(mark.note, 16, color: muted, height: 1.3, lines: 2)
                  else if (mark.chapter case final chapter?)
                    text(
                      context.words.aiBookChapter(chapter),
                      14,
                      color: muted,
                    ),
                ],
              ),
            ),
            grow: false,
            radius: 12,
          ),
      ],
    ),
  );

  Widget _tools(BuildContext context) {
    final w = context.words;
    final desk = rooms.desk;
    final started = (desk.chat.book?.percent ?? 0) > 0;
    void act(ChatAction action) => unawaited(desk.send(action: action));
    final due = space?.cardsDue ?? 0;
    final tools = [
      if (ai) ...[
        (w.studyRecap, Icons.history, () => act(ChatAction.recap)),
        (w.aiBookPeople, Icons.people_outline, () => act(ChatAction.people)),
        (w.studyQuiz, Icons.help_outline, () => act(ChatAction.quiz)),
      ],
      if (due > 0) (w.aiBookDue(due, due), Icons.style_outlined, _review),
    ];
    return AnimatedSize(
      duration: motion(context, 260),
      curve: curve,
      alignment: Alignment.topCenter,
      child: !started || tools.isEmpty
          ? const SizedBox(width: double.infinity, height: 4)
          : Padding(
              padding: const EdgeInsets.fromLTRB(12, 24, 12, 0),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  for (final (label, icon, run) in tools)
                    Expanded(
                      child: Press(
                        label,
                        run,
                        Column(
                          spacing: 7,
                          children: [
                            GlassSurface(
                              child: SizedBox.square(
                                dimension: 50,
                                child: Center(
                                  child: WpGlyph(
                                    icon,
                                    size: 22,
                                    color: Tones.of(context).ink,
                                  ),
                                ),
                              ),
                            ),
                            MediaQuery.withClampedTextScaling(
                              maxScaleFactor: 1.5,
                              child: text(
                                label,
                                14,
                                height: 1.2,
                                lines: 2,
                                align: TextAlign.center,
                                color: Tones.of(context).coverCaption,
                              ),
                            ),
                          ],
                        ),
                        grow: false,
                        radius: 16,
                      ),
                    ),
                ],
              ),
            ),
    );
  }

  Widget _none(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(44, 40, 44, 0),
    child: text(
      widget.room is BookRoom
          ? context.words.aiBookFirst
          : context.words.aiProjectFirst,
      17,
      height: 1.36,
      color: Tones.of(context).coverCaption,
      align: TextAlign.center,
    ),
  );

  Iterable<Widget> _list(
    BuildContext context,
    List<SavedChat> chats,
    DateTime now,
  ) sync* {
    final own = widget.room is BookRoom;
    final shown = all ? chats : chats.take(few).toList();
    final rest = chats.length - shown.length;
    yield SliverPadding(
      padding: const EdgeInsets.fromLTRB(20, 30, 20, 4),
      sliver: SliverToBoxAdapter(child: ChatHeading(context.words.aiBookChats)),
    );
    yield SliverPadding(
      padding: const EdgeInsets.symmetric(horizontal: 20),
      sliver: SliverList.builder(
        itemCount: shown.length + (rest > 0 ? 1 : 0),
        itemBuilder: (context, i) {
          if (i == shown.length) {
            return Press(
              context.words.aiChatsMore(rest),
              () => setState(() => all = true),
              Padding(
                padding: const EdgeInsets.symmetric(vertical: 12),
                child: text(
                  context.words.aiChatsMore(rest),
                  17,
                  tracking: -.2,
                  color: Tones.of(context).accent,
                ),
              ),
              grow: false,
              radius: 10,
            );
          }
          final chat = shown[i];
          return ChatActions(
            rooms,
            chat,
            key: ValueKey(chat.id),
            open: () => widget.open(chat),
            opened: opened,
            label: ChatLine.label(context, chat, now),
            child: own
                ? Padding(
                    padding: const EdgeInsets.symmetric(vertical: 10),
                    child: ChatLine(chat, now),
                  )
                : ChatTile(rooms, chat, now),
          );
        },
      ),
    );
  }
}
