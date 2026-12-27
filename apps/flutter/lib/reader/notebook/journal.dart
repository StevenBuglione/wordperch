import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/catalog.dart';
import '../../data/notebook/page_writer.dart' show freshId;
import '../../domain/notebook/block.dart';
import '../../domain/notebook/journal.dart';
import '../../domain/notebook/steps.dart';
import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/haptics.dart';
import '../../ui/pane_stack.dart';
import '../../ui/spoken_turn.dart';
import '../components.dart';
import '../composer/book_tint.dart';
import '../i18n/language.dart';
import '../intelligence/connect_here.dart';
import '../page_top.dart';
import '../phone_chrome.dart';
import '../wide/beside.dart';
import '../wide/column.dart';
import 'doors.dart';
import 'home.dart' show talkAbout;
import 'light.dart';
import 'page/whole.dart' show WholeRow;
import 'page_cover.dart';
import 'people.dart';
import 'rows.dart';
import 'shelf.dart';
import 'thread.dart';
import 'whole_making.dart';

enum _Bit { read, page, note }

class JournalPage extends StatefulWidget {
  const JournalPage(
    this.doors,
    this.shelf,
    this.book, {
    required this.back,
    required this.page,
    required this.write,
    required this.note,
    required this.made,
    this.told,
    super.key,
  });
  final Widget? told;
  final NotesDoors doors;
  final NotesShelf shelf;
  final BookNotes book;
  final VoidCallback back, write;
  final ValueChanged<String> page, note;
  final ValueChanged<List<PageBlock>> made;

  @override
  State<JournalPage> createState() => _JournalPageState();
}

class _JournalPageState extends State<JournalPage> {
  final scroll = ScrollController();
  final spread = <JournalPlace>{};
  final _older = <Journal>[];
  late final making = WholeMaking(shelf.session, id);
  CatalogBook? found;
  bool reading = false, finished = false;

  String get id => widget.book.book;
  NotesShelf get shelf => widget.shelf;

  @override
  void initState() {
    super.initState();
    unawaited(shelf.openJournal(id));
    unawaited(_find());
    unawaited(_ended());
  }

  Future<void> _find() async {
    final book = await widget.doors.book(id);
    if (mounted) setState(() => found = book);
  }

  Future<void> _ended() async {
    try {
      final marks = await shelf.session.browse.marks(id);
      if (mounted) setState(() => finished = marks['finished'] == true);
    } on ApiFailure catch (_) {}
  }

  @override
  void dispose() {
    shelf.leaveJournal(id);
    making.dispose();
    scroll.dispose();
    super.dispose();
  }

  Journal? get journal {
    final now = shelf.journal(id);
    if (now == null) return null;
    return _older.fold<Journal>(now, (all, more) => all.older(more));
  }

  int? get here {
    if (finished) return null;
    final book = found;
    final spot = shelf.session.readingSpot.value;
    if (spot != null && spot.book.id == id) return spot.chapter;
    if (book == null || book.percent >= 100) return null;
    return book.percent > 0 ? book.chapter : null;
  }

  Future<void> _more(String before) async {
    if (reading) return;
    setState(() => reading = true);
    try {
      final more = await shelf.desk.remote.journal(id, before: before);
      if (mounted) setState(() => _older.add(more));
    } on ApiFailure catch (_) {
      if (mounted) toast(context, context.words.pagesUnread);
    }
    if (mounted) setState(() => reading = false);
  }

  Future<void> _read(Scrap scrap) async {
    final spot = scrap.spot;
    if (spot == null) return widget.note(scrap.id);
    final opened = await widget.doors.passage(
      id,
      spot.href,
      scrap.quote,
      at: spot.start,
    );
    if (!opened && mounted) toast(context, context.words.pagesPassageAway);
  }

  Future<void> _hold(BuildContext anchor, Scrap scrap) async {
    final w = context.words;
    Haptics.press();
    final choice = await showGlassMenu<_Bit>(
      anchor,
      dismiss: w.commonClose,
      items: [
        if (scrap.spot != null)
          GlassMenuItem(
            _Bit.read,
            w.pagesOpenPassage,
            Icons.menu_book_outlined,
          ),
        GlassMenuItem(_Bit.page, w.pagesFromThis, Icons.edit_square),
        if (scrap.kind != ScrapKind.question)
          GlassMenuItem(_Bit.note, w.pagesOpenNote, Icons.open_in_new),
      ],
    );
    if (choice == null || !mounted) return;
    switch (choice) {
      case _Bit.read:
        await _read(scrap);
      case _Bit.note:
        widget.note(scrap.id);
      case _Bit.page:
        widget.made(blocksOf(scrap, id));
    }
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([shelf, shelf.session.readingSpot, making]),
    builder: (context, _) => BookTint(shelf.session, id, (context, tint) {
      final journal = this.journal;
      final w = context.words;
      final here = this.here;
      final beside = BesideList.of(context) != null;
      final thread = journal == null ? null : threadOf(journal, here: here);
      final items = thread == null || journal!.empty
          ? const <ThreadItem>[]
          : threadItems(w, thread, here: here, spread: spread);
      return Stack(
        fit: StackFit.expand,
        clipBehavior: Clip.none,
        children: [
          NotesLight(shelf.session, id, strength: .66),
          SpokenTurn(
            1,
            child: ReachTop(
              (context, status) => CustomScrollView(
                controller: scroll,
                clipBehavior: Clip.none,
                physics: const AlwaysScrollableScrollPhysics(
                  parent: BouncingScrollPhysics(),
                ),
                slivers: WideColumn.slivers(context, [
                  SliverToBoxAdapter(
                    child: SizedBox(height: status + (beside ? 22 : 68)),
                  ),
                  SliverToBoxAdapter(child: _head(context, journal)),
                  SliverToBoxAdapter(
                    child: Padding(
                      padding: const EdgeInsets.fromLTRB(
                        UiEdge.page,
                        20,
                        UiEdge.page,
                        30,
                      ),
                      child: Align(
                        alignment: AlignmentDirectional.centerStart,
                        child: ConstrainedBox(
                          constraints: BoxConstraints(
                            maxWidth: beside ? 420 : double.infinity,
                          ),
                          child: NotesPills(
                            write: widget.write,
                            writeLabel: w.pagesWrite,
                            talkLabel: w.pagesTalk,
                            talk: widget.doors.ask == null
                                ? null
                                : () => unawaited(
                                    talkAbout(
                                      widget.doors,
                                      id,
                                      () => w.pagesTalkAbout(widget.book.title),
                                    ),
                                  ),
                          ),
                        ),
                      ),
                    ),
                  ),
                  if (widget.told case final told?)
                    SliverToBoxAdapter(child: told),
                  if (_whole(w, journal) case final whole?)
                    SliverToBoxAdapter(
                      child: Padding(
                        padding: const EdgeInsets.fromLTRB(22, 0, 22, 26),
                        child: whole,
                      ),
                    ),
                  if (journal == null)
                    SliverToBoxAdapter(child: _wait(context))
                  else if (journal.empty)
                    SliverToBoxAdapter(
                      child: Padding(
                        padding: const EdgeInsets.fromLTRB(
                          UiEdge.page,
                          6,
                          UiEdge.page,
                          0,
                        ),
                        child: text(
                          w.pagesJournalEmpty,
                          17,
                          height: 1.42,
                          color: Tones.of(context).coverCaption,
                        ),
                      ),
                    )
                  else ...[
                    if (thread!.people.isNotEmpty)
                      SliverToBoxAdapter(
                        child: PeopleStrip(
                          thread.people,
                          tint,
                          (person) => widget.page(person.id),
                        ),
                      ),
                    SliverPadding(
                      padding: const EdgeInsets.symmetric(
                        horizontal: UiEdge.page,
                      ),
                      sliver: SliverList.builder(
                        itemCount: items.length,
                        itemBuilder: (context, i) => _column(
                          beside,
                          ThreadLine(
                            straight: beside,
                            items[i],
                            tint: tint,
                            from: i / items.length,
                            to: (i + 1) / items.length,
                            last: i == items.length - 1,
                            page: widget.page,
                            scrap: (scrap) => unawaited(_read(scrap)),
                            hold: (anchor, scrap) =>
                                unawaited(_hold(anchor, scrap)),
                            rest: (place) => setState(() => spread.add(place)),
                          ),
                        ),
                      ),
                    ),
                    if (journal.next case final next?)
                      SliverToBoxAdapter(
                        child: Padding(
                          padding: const EdgeInsets.fromLTRB(
                            UiEdge.page,
                            26,
                            UiEdge.page,
                            0,
                          ),
                          child: NotesPill(
                            reading ? w.commonLoading : w.pagesOlder,
                            () => unawaited(_more(next)),
                          ),
                        ),
                      ),
                  ],
                  SliverToBoxAdapter(
                    child: SizedBox(
                      height: PhoneChrome.clearanceOf(context) + 40,
                    ),
                  ),
                ]),
              ),
            ),
          ),
          if (!beside)
            PositionedDirectional(
              top: 8,
              start: displayOf(context).roomy ? WideColumn.side(context) : 16,
              child: SpokenTurn(
                0,
                child: GlassSurface(
                  child: circle(
                    w.commonBack,
                    Icons.chevron_left,
                    widget.back,
                    flat: true,
                    size: 48,
                  ),
                ),
              ),
            ),
        ],
      );
    }),
  );

  static Widget _column(bool beside, Widget line) => beside
      ? Align(
          alignment: AlignmentDirectional.topStart,
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 34 + 680),
            child: line,
          ),
        )
      : line;

  Widget? _whole(ReaderStrings w, Journal? journal) {
    final page = journal?.onePage;
    if (page != null && !making.running) {
      return NotesRow(
        name: w.pagesWhole,
        detail: w.pagesWholeAbout,
        icon: Icons.auto_stories_outlined,
        run: () => widget.page(page.id),
      );
    }
    if (!making.running && !(journal?.canMakeOnePage ?? false)) return null;
    return WholeRow(
      making,
      name: w.pagesWholeMake,
      detail: w.pagesWholeAbout,
      run: () => unawaited(_make()),
    );
  }

  Future<void> _make() async {
    final failed = context.words.pagesWholeFailed;
    final made = await making.make();
    if (!made && mounted) tellUnmade(context, making, failed);
  }

  Widget _head(BuildContext context, Journal? journal) {
    final w = context.words;
    final tone = Tones.of(context);
    final large = MediaQuery.textScalerOf(context).scale(16) > 22;
    final pages = journal?.pageCount ?? widget.book.pages;
    final asked = journal?.questions.length ?? 0;
    final kept = BesideList.of(context) == null
        ? journal?.scrapCount ?? widget.book.notes
        : widget.book.notes;
    final said = [
      if (pages > 0) pages == 1 ? w.pagesOne : w.pagesMany(pages),
      if (asked > 0)
        asked == 1 ? w.pagesQuestionOne : w.pagesQuestionMany(asked)
      else if (kept > 0)
        kept == 1 ? w.pagesNoteOne : w.pagesNoteMany(kept),
    ].join(', ');
    final cover = SizedBox(
      width: 104,
      height: 156,
      child: SharedPiece(
        'journal:$id',
        size: 104,
        child: PageCover(shelf.session, id, widget.book.title, 104),
      ),
    );
    final title = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 10,
      children: [
        Semantics(
          header: true,
          child: Text(
            widget.book.title,
            style: type(
              34,
              book: !displayOf(context).mobile,
              weight: displayOf(context).mobile
                  ? FontWeight.w700
                  : FontWeight.w500,
              height: 1.02,
              tracking: -.8,
              color: tone.ink,
              optical: true,
            ),
          ),
        ),
        if (said.isNotEmpty)
          text(said, 15, height: 1.35, color: tone.coverCaption),
      ],
    );
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
      child: large
          ? Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 18,
              children: [cover, title],
            )
          : Row(
              crossAxisAlignment: CrossAxisAlignment.end,
              spacing: 18,
              children: [
                cover,
                Expanded(child: title),
              ],
            ),
    );
  }

  Widget _wait(BuildContext context) {
    final w = context.words;
    if (!shelf.lost.contains(id)) {
      return const Padding(
        padding: EdgeInsets.only(top: 40),
        child: Center(child: CircularProgressIndicator.adaptive()),
      );
    }
    return Padding(
      padding: const EdgeInsets.fromLTRB(UiEdge.page, 10, UiEdge.page, 0),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          text(
            w.pagesUnread,
            17,
            height: 1.4,
            color: Tones.of(context).coverCaption,
          ),
          TextButton(
            style: TextButton.styleFrom(padding: EdgeInsets.zero),
            onPressed: () => unawaited(shelf.openJournal(id)),
            child: text(
              w.commonTryAgain,
              17,
              weight: FontWeight.w600,
              color: Tones.of(context).accent,
            ),
          ),
        ],
      ),
    );
  }
}

List<PageBlock> blocksOf(Scrap scrap, String book) {
  final spot = scrap.spot;
  final source = {
    'kind': scrap.kind == ScrapKind.question ? 'message' : 'note',
    'id': scrap.id,
    'book': book,
    'thread': ?scrap.thread,
    if (spot != null) ...{
      'href': spot.href,
      'start': spot.start,
      'end': spot.end,
    },
    'chapter': ?scrap.chapter,
  };
  final quote = scrap.quote.trim(), said = scrap.text.trim();
  return [
    if (scrap.kind == ScrapKind.question)
      PageBlock(
        id: freshId(),
        wire: LineKind.prompt.name,
        text: said.isEmpty ? quote : said,
        sources: [source],
      )
    else ...[
      if (quote.isNotEmpty)
        PageBlock(
          id: freshId(),
          wire: LineKind.passage.name,
          text: quote,
          fields: {'chapter': ?scrap.chapter},
          sources: [source],
        ),
      if (said.isNotEmpty)
        PageBlock(
          id: freshId(),
          text: said,
          sources: [if (quote.isEmpty) source],
        ),
    ],
  ];
}

List<PageStep> writing(List<PageBlock> blocks) => [
  for (final (i, block) in blocks.indexed)
    InsertBlock(block, (after: i == 0 ? null : blocks[i - 1].id, near: i)),
];
