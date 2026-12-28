import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/chat_attachment.dart';
import '../../domain/chat_memory.dart';
import '../../domain/chat_projects.dart';
import '../../domain/chat_shelf.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/riding_title.dart';
import '../../ui/small_title.dart';
import '../../ui/spoken_turn.dart';
import '../../ui/top_middle.dart';
import '../../ui/unbroken.dart';
import '../../ui/wp_glyph.dart';
import '../book_standing.dart';
import '../chapter_name.dart';
import '../composer/panels.dart' show pickHighlight;
import '../i18n/language.dart';
import '../page_top.dart';
import '../phone_chrome.dart';
import '../wide/column.dart';
import 'actions.dart';
import 'cards.dart';
import 'cover.dart';
import 'dock_line.dart';
import 'group.dart';
import 'heading.dart';
import 'known.dart';
import 'light.dart';
import 'line.dart';
import 'memory.dart';
import 'projects.dart';
import 'rooms.dart';
import 'search.dart';
import 'undo.dart';
import 'waiting.dart';
import 'words.dart';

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
  bool all = false;
  String? placed;
  static const few = 5;
  ChatRooms get rooms => widget.rooms;

  BookMemory get memory => rooms.memory;
  String? get book => switch (widget.room) {
    BookRoom(:final id) => id,
    _ => null,
  };
  String? get place => widget.room.place;
  bool get shared => widget.room is ProjectRoom;
  BookSpace? get space => memory.of(place ?? '');
  String? get problem => memory.problem(place ?? '');

  Future<void> _review(String book) async {
    await reviewBook(context, rooms.desk.session, book);
    await memory.load(book);
  }

  void _again() {
    if (place case final place?) unawaited(memory.load(place));
    unawaited(rooms.load());
  }

  bool get ai => space?.ai ?? true;

  List<KnownLine> get known => space?.known ?? widget.room.known;

  @override
  void dispose() {
    scroll.dispose();
    opened.dispose();
    super.dispose();
  }

  List<SavedChat> get chats => [
    for (final chat in rooms.chatsIn(widget.room) ?? const <SavedChat>[])
      if (widget.room.holds(chat)) chat,
  ];

  List<ChatVolume> get books => widget.room.books;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([rooms, rooms.desk]),
    builder: (context, _) {
      final session = rooms.desk.session;
      final now = DateTime.now();
      final chats = this.chats;
      final known = this.known;
      return RidingTitles(
        child: Stack(
          fit: StackFit.expand,
          clipBehavior: Clip.none,
          children: [
            RoomLight(session, books.firstOrNull?.id, reach: .62),
            SpokenTurn(
              1,
              child: NotificationListener<ScrollStartNotification>(
                onNotification: (_) {
                  opened.value = null;
                  return false;
                },
                child: ReachTop(
                  (context, status) => CustomScrollView(
                    controller: scroll,
                    clipBehavior: Clip.none,
                    physics: const AlwaysScrollableScrollPhysics(
                      parent: BouncingScrollPhysics(),
                    ),
                    keyboardDismissBehavior:
                        ScrollViewKeyboardDismissBehavior.onDrag,
                    slivers: WideColumn.slivers(context, [
                      SliverToBoxAdapter(child: SizedBox(height: status)),
                      SliverToBoxAdapter(child: _subject(context)),
                      if (widget.room is BookRoom && !_abreast(context))
                        SliverToBoxAdapter(child: _tools(context)),
                      SliverToBoxAdapter(child: _state(context)),
                      if (_notes(context) case final lines
                          when lines.isNotEmpty)
                        SliverToBoxAdapter(child: _told(context, lines)),
                      SliverToBoxAdapter(
                        child: AnimatedSize(
                          duration: motion(context, 260),
                          curve: curve,
                          alignment: Alignment.topCenter,
                          child: KnownPassage(
                            known,
                            showWhatIsKnown,
                            later: ai && (space?.knownLater ?? false),
                            shared: shared,
                          ),
                        ),
                      ),
                      if (!ai || rooms.chats == null && rooms.problem != null)
                        const SliverToBoxAdapter()
                      else if (rooms.chats == null)
                        const SliverPadding(
                          padding: EdgeInsets.only(top: 34),
                          sliver: WaitingChats(),
                        )
                      else if (chats.isEmpty)
                        SliverToBoxAdapter(child: _none(context))
                      else
                        ..._list(context, chats, now),
                      if (widget.room case ProjectRoom(:final project))
                        SliverToBoxAdapter(child: ProjectShelf(rooms, project)),
                      for (final moved in space?.moved ?? const <MovedChats>[])
                        SliverToBoxAdapter(child: _moved(context, moved)),
                      if (space case final found? when found.kept.isNotEmpty)
                        SliverToBoxAdapter(child: _marks(context, found)),
                      SliverToBoxAdapter(
                        child: DockRoom(
                          (_, top) => SizedBox(height: top + DockRoom.rest),
                        ),
                      ),
                    ]),
                  ),
                ),
              ),
            ),
            PositionedDirectional(
              top: 6,
              start: WideColumn.side(context),
              child: SpokenTurn(0, child: _back(context)),
            ),
            if (widget.room case ProjectRoom(:final project))
              PositionedDirectional(
                top: 6,
                end: WideColumn.side(context),
                child: SpokenTurn(.2, child: ProjectMenu(rooms, project)),
              ),
            Positioned(
              top: 6,
              left: WideColumn.side(context) + 56,
              right: WideColumn.side(context) + 56,
              height: 46,
              child: SpokenTurn(
                0.1,
                child: ClearOfMiddle(
                  ArrivingTitle(
                    under: PhoneChrome.statusOf(context) + 52,
                    SmallTitle(widget.room.name),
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

  List<String> _notes(BuildContext context) {
    final w = context.words;
    final found = space;
    if (found == null || !found.ai) return const [];
    return [
      for (final book in found.project?.books ?? const <ProjectBook>[])
        if (book.standing == BookAccess.closed)
          w.aiProjectClosed(book.title)
        else if (book.standing == BookAccess.private)
          w.aiProjectPrivate(book.title),
      if (found.project != null &&
          !found.knownLater &&
          found.laterChats + found.laterKnown > 0)
        w.aiProjectWaits,
    ];
  }

  Widget _told(BuildContext context, List<String> lines) => Padding(
    padding: const EdgeInsets.fromLTRB(20, 18, 20, 0),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 8,
      children: [
        for (final line in lines)
          text(
            line,
            15,
            height: 1.36,
            color: Tones.of(context).coverCaption,
            phone: PhoneText.second,
          ),
      ],
    ),
  );

  Widget _moved(BuildContext context, MovedChats moved) {
    final line = context.words.aiProjectMoved(moved.name);
    final project = rooms.projectNamed(moved.project);
    return Padding(
      padding: const EdgeInsets.fromLTRB(20, 14, 20, 0),
      child: Align(
        alignment: AlignmentDirectional.centerStart,
        child: Press(
          line,
          () => project == null ? null : rooms.enter(ProjectRoom(project)),
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 10),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              spacing: 5,
              children: [
                Flexible(
                  child: text(
                    line,
                    17,
                    lines: 2,
                    color: Tones.of(context).accent,
                    phone: PhoneText.body,
                  ),
                ),
                WpGlyph(
                  Icons.chevron_right,
                  size: 17,
                  color: Tones.of(context).accent,
                ),
              ],
            ),
          ),
          grow: false,
          radius: 10,
        ),
      ),
    );
  }

  void showWhatIsKnown() => unawaited(
    showKnown(
      context,
      memory,
      place: place,
      fixed: widget.room.known,
      name: _named,
      open: _source,
    ),
  );

  SavedChat? _kept(KnownSource source) =>
      rooms.chats?.where((chat) => chat.id == source.thread).firstOrNull;

  String _named(BuildContext context, KnownSource source) =>
      switch (_kept(source)) {
        final chat? => chatName(context, chat),
        _ => source.title,
      };

  void _source(KnownSource source) => widget.open(
    _kept(source) ??
        SavedChat({
          'id': source.thread,
          'title': source.title,
          'updatedAt': 0,
          'book': book,
          'bookTitle': widget.room.name,
        }),
  );

  Widget _state(BuildContext context) {
    final w = context.words;
    final id = place;
    final trouble = problem ?? (rooms.chats == null ? rooms.problem : null);
    final (String line, String? act, VoidCallback? run) = switch (null) {
      _ when id != null && !ai => (
        shared ? w.aiProjectAiOff : w.aiBookAiOff,
        shared ? w.aiProjectForgetAll : w.aiBookForgetAll,
        () => unawaited(forgetBook(context, memory, id)),
      ),
      _ when trouble == null => ('', null, null),
      _ when rooms.offline => (
        space != null
            ? w.aiBookStale
            : shared
            ? w.aiProjectWaitsOnline
            : w.aiBookWaitsOnline,
        null,
        null,
      ),
      _ => (trouble, w.commonTryAgain, _again),
    };
    return AnimatedSize(
      duration: motion(context, 260),
      curve: curve,
      alignment: Alignment.topCenter,
      child: line.isEmpty
          ? const SizedBox(width: double.infinity)
          : Padding(
              padding: const EdgeInsets.fromLTRB(36, 26, 36, 0),
              child: Column(
                children: [
                  Semantics(
                    liveRegion: true,
                    child: text(
                      line,
                      16,
                      height: 1.36,
                      align: TextAlign.center,
                      color: Tones.of(context).coverCaption,
                      phone: PhoneText.body,
                    ),
                  ),
                  if (act != null && run != null)
                    Press(
                      act,
                      run,
                      Padding(
                        padding: const EdgeInsets.all(12),
                        child: text(
                          act,
                          16,
                          weight: FontWeight.w600,
                          align: TextAlign.center,
                          color: ai
                              ? Tones.of(context).accent
                              : Theme.of(context).colorScheme.error,
                          phone: PhoneText.body,
                        ),
                      ),
                      grow: false,
                      radius: 12,
                    ),
                ],
              ),
            ),
    );
  }

  Widget _back(BuildContext context) => GlassSurface(
    child: circle(
      context.words.appTabChats,
      Icons.arrow_back_ios_new,
      widget.back,
      flat: true,
      size: 46,
    ),
  );

  bool _large(BuildContext context) =>
      MediaQuery.textScalerOf(context).scale(17) > 26;

  bool _abreast(BuildContext context) =>
      displayOf(context).short && !_large(context);

  Widget _subject(BuildContext context) {
    final session = rooms.desk.session;
    final goal = widget.room.goal;
    final width = _large(context) ? 96.0 : 134.0;
    final abreast = _abreast(context);
    final align = abreast ? TextAlign.start : TextAlign.center;
    final cover = RoomCover(
      books.length == 1
          ? ChatCover(session, books.first, width)
          : CoverSpread(session, books, width * .9),
      book ?? '${widget.room.key}',
      lands: true,
    );
    final words = Column(
      crossAxisAlignment: abreast
          ? CrossAxisAlignment.start
          : CrossAxisAlignment.center,
      children: [
        Semantics(
          header: true,
          child: LargeTitle(
            text(
              widget.room.name,
              25,
              weight: FontWeight.w700,
              tracking: -.6,
              height: 1.16,
              lines: 3,
              align: align,
              phone: PhoneText.heading,
            ),
          ),
        ),
        if (goal ?? _place(context) case final line?) ...[
          gap(5),
          text(
            line,
            16,
            color: Tones.of(context).coverCaption,
            align: align,
            phone: PhoneText.body,
          ),
        ],
        if (abreast && widget.room is BookRoom) _tools(context),
      ],
    );
    if (abreast) {
      return Padding(
        padding: const EdgeInsets.fromLTRB(72, 26, 16, 0),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.end,
          children: [
            cover,
            gap(30),
            Expanded(child: words),
          ],
        ),
      );
    }
    return Padding(
      padding: const EdgeInsets.fromLTRB(28, 26, 28, 0),
      child: Column(children: [cover, gap(20), words]),
    );
  }

  String? _place(BuildContext context) {
    final book = rooms.desk.chat.book;
    final here = this.book;
    if (book == null || book.id != here) return placed;
    if (book.percent <= 0) return placed = null;
    final spot = rooms.desk.session.readingSpot.value;
    final w = context.words;
    final (chapter, title) = spot?.book.id == here
        ? (spot!.chapterSaid, spot.chapterTitle)
        : book.chapter == null
        ? (rooms.desk.chapter, null)
        : (book.chapterSaid, book.chapterTitle);
    return placed = [
      ?shortChapter(w, chapter, title),
      w.readSoFar(book),
    ].join(' · ');
  }

  void _quote(KeptPassage mark) {
    rooms.desk.attach(
      ChatAttachment(
        kind: AttachmentKind.highlight,
        title: ChatAttachment.excerpt(mark.quote),
        body: ChatAttachment.clip(mark.quote, ChatAttachment.quoteLimit),
        book: book,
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
          open: () => unawaited(pickHighlight(context, rooms.desk, book!)),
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
                  text(
                    mark.quote,
                    18,
                    book: true,
                    height: 1.36,
                    lines: 3,
                    phone: PhoneText.body,
                  ),
                  if (mark.note.isNotEmpty)
                    text(
                      mark.note,
                      16,
                      color: muted,
                      height: 1.3,
                      lines: 2,
                      phone: PhoneText.second,
                    )
                  else if (mark.chapter case final chapter?)
                    text(
                      context.words.aiBookChapter(chapter),
                      14,
                      color: muted,
                      phone: PhoneText.second,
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
      if (book case final book? when due > 0)
        (
          w.aiBookDue(due, due),
          Icons.style_outlined,
          () => unawaited(_review(book)),
        ),
    ];
    return AnimatedSize(
      duration: motion(context, 260),
      curve: curve,
      alignment: Alignment.topCenter,
      child: !started || tools.isEmpty
          ? const SizedBox(width: double.infinity, height: 4)
          : Padding(
              padding: _abreast(context)
                  ? const EdgeInsets.only(top: 22)
                  : const EdgeInsets.fromLTRB(12, 24, 12, 0),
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
                              child: Unbroken.of(
                                context,
                                text(
                                  label,
                                  14,
                                  height: 1.2,
                                  lines: 2,
                                  align: TextAlign.center,
                                  color: Tones.of(context).coverCaption,
                                  phone: PhoneText.second,
                                ),
                              ),
                            ),
                          ],
                        ),
                        grow: false,
                        radius: UiCorner.card,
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
      widget.room.none(context.words),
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
    final rest = rooms.more(
      widget.room,
      held: chats.length,
      shown: shown.length,
    );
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
              radius: UiCorner.cell,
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
                : ChatTile(rooms, chat, now, flat: true),
          );
        },
      ),
    );
  }
}
