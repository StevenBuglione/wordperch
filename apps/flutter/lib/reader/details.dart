import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/api/models.g.dart' show AudiobookDetails;
import '../data/browse.dart';
import '../data/catalog.dart';
import '../data/discovery.dart';
import '../data/plays_here.dart';
import '../data/recorded_details.dart';
import '../data/remote.dart';
import '../domain/reader_citation.dart';
import '../kit.dart';
import '../ui/clear_top.dart';
import '../ui/faded_glass.dart';
import '../ui/glass_menu.dart';
import '../ui/leave_page.dart';
import '../ui/menu_look.dart';
import '../ui/riding_title.dart';
import '../ui/small_title.dart';
import '../ui/space_above.dart';
import '../ui/spoken_turn.dart';
import '../ui/top_row.dart';
import 'admin/correct_chapters.dart';
import 'admin/recorded_match.dart';
import 'artwork.dart';
import 'book_actions.dart';
import 'book_header.dart';
import 'book_material.dart';
import 'book_menu_answers.dart';
import 'book_overview.dart';
import 'book_route.dart';
import 'book_sections.dart';
import 'collection_chrome.dart';
import 'collection_page.dart';
import 'components.dart';
import 'copies.dart';
import 'cover_stage.dart';
import 'desktop_escape.dart';
import 'device_style.dart';
import 'dock_scroll.dart';
import 'download_controls.dart';
import 'finished_book.dart';
import 'front/couch/book.dart';
import 'front/parts.dart' show FrontHeading;
import 'i18n/language.dart';
import 'landscape_dock.dart';
import 'library_session.dart';
import 'listening/play_book.dart';
import 'music/rows.dart';
import 'nested_phone_bar.dart';
import 'original_file.dart';
import 'phone_book_panel.dart';
import 'plugins/views.dart';
import 'portrait_dock.dart';
import 'primary_bar.dart';
import 'recording_keep.dart';
import 'remote_screen.dart';
import 'rereads.dart';
import 'screen/row.dart';
import 'search_groups.dart';
import 'shelf_player.dart';
import 'shelves.dart';
import 'watch/phone_rows.dart';
import 'wide/book.dart';
import 'wide/book_page.dart';
import 'wide/parts.dart';

class BookDetails extends StatefulWidget {
  const BookDetails(
    this.session,
    this.book,
    this.open,
    this.read, {
    required this.listen,
    this.navigation,
    this.dock,
    this.saved,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final BookAction open;
  final void Function(CatalogBook, String?, [ReaderCitation?]) read;
  final BookAction listen;
  final PrimaryBar Function(BuildContext)? navigation;
  final ShelfPlayer? dock;
  final Future<void>? saved;
  @override
  State<BookDetails> createState() => _BookDetails();
}

class _BookDetails extends State<BookDetails> with Rereads<BookDetails> {
  @override
  LibrarySession get source => widget.session;
  @override
  void reread() => refresh();

  int menuRevision = 0, tab = 0;
  bool wholeSynopsis = false, wholeChapters = false, shared = false;
  final scroll = ScrollController();
  final jacketKey = GlobalKey();
  static const _chapterWaits = [3, 5, 10, 20, 40, 60];
  Timer? chapterTimer;
  int chapterTries = 0;
  late CatalogBook now = widget.book;
  late Future<Details> view = load();
  Future<Details> load() async {
    await widget.saved;
    final session = widget.session;
    final rate = mounted
        ? StyleScope.of(context)?.settings.recordedRate ?? 1
        : 1.0;
    final found = await session.catalog.details(widget.book.id);
    var details = Details.fromJson(found);
    if (details.book case CatalogBook(:final recorded, :final recording?)) {
      if (recorded) {
        final copy = await session.recordings.details(recording.id);
        details = RecordedDetails.of(found, copy, rate);
      } else if (unheardFormats.value.isNotEmpty) {
        final copy = await _beside(session.recordings.details(recording.id));
        details = Details.fromJson(found, recording: copy);
      }
    }
    session.tellGone(widget.book.id, gone: details.unavailable);
    shared = details.shared;
    if (mounted) setState(() => now = details.book);
    awaitChapters(details);
    return details;
  }

  static Future<AudiobookDetails?> _beside(
    Future<AudiobookDetails> asked,
  ) async {
    try {
      return await asked;
    } on ApiFailure catch (_) {
      return null;
    }
  }

  bool preparing(Details details) =>
      details.canRead &&
      details.sections.isEmpty &&
      !widget.session.offline &&
      chapterTries < _chapterWaits.length;

  void awaitChapters(Details details) {
    chapterTimer?.cancel();
    if (!mounted || !preparing(details)) return;
    chapterTimer = Timer(
      Duration(seconds: _chapterWaits[chapterTries]),
      () => unawaited(lookForChapters(details)),
    );
  }

  Future<void> lookForChapters(Details shown) async {
    chapterTries++;
    try {
      final details = await load();
      if (mounted) {
        setState(() {
          view = Future.value(details);
        });
      }
    } on ApiFailure catch (_) {
      awaitChapters(shown);
      if (mounted) setState(() {});
    }
  }

  void go(CatalogBook book, String? href, [ReaderCitation? citation]) =>
      switch (RecordedDetails.chapterOf(href)) {
        final chapter? => unawaited(
          playBook(context, widget.session, book, chapter: chapter),
        ),
        null => widget.read(book, href, citation),
      };

  late final answers = BookMenuAnswers(widget.session, widget.book);
  bool asked = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (asked || !displayOf(context).mobile) return;
    asked = true;
    answers
      ..ask()
      ..askMarks().ignore();
  }

  @override
  void initState() {
    super.initState();
    widget.session.addListener(refresh);
    unheardFormats.addListener(_heardFormats);
    if (widget.book.recording != null) {
      unawaited(correctsChapters(widget.session).then((may) => admin = may));
    }
  }

  void _heardFormats() =>
      now.recording == null || now.recorded ? setState(() {}) : refresh();
  void refresh() => setState(() {
    view = orKept(load(), view);
  });
  @override
  void dispose() {
    widget.session.removeListener(refresh);
    chapterTimer?.cancel();
    unheardFormats.removeListener(_heardFormats);
    answers.dispose();
    scroll.dispose();
    super.dispose();
  }

  Future<void> author(String name, [BuildContext? source]) async {
    final target = source ?? context;
    try {
      final writers = (await widget.session.browse.search(
        name,
      )).groups.where((v) => v.type == GroupType.author).toList();
      if (!mounted ||
          !target.mounted ||
          ModalRoute.of(target)?.isCurrent != true) {
        return;
      }
      final exact = writers
          .where((v) => v.name.toLowerCase() == name.toLowerCase())
          .toList();
      if (exact.length == 1) {
        await showGroup(
          target,
          widget.session,
          widget.open,
          GroupType.author,
          exact.single.id,
        );
      } else if (writers.isEmpty) {
        await showPage<void>(
          target,
          CollectionDock.browse(
            context,
            GroupIndex(widget.session, widget.open, GroupType.author),
          ),
        );
      } else {
        await showPanel<void>(
          target,
          CollectionChrome.carry(
            context,
            Column(
              children: [
                for (final w in writers)
                  GroupRow(widget.session, widget.open, w),
              ],
            ),
          ),
        );
      }
    } on Object catch (e) {
      if (target.mounted) toast(target, humanError(e));
    }
  }

  bool admin = false;
  bool get joins => admin && now.recorded && !widget.session.offline;
  String? get corrects => switch (now.recording) {
    final copy? when admin && copy.playable && !widget.session.offline =>
      copy.id,
    _ => null,
  };

  Future<void> join() async {
    final session = widget.session;
    if (!await addToOwnBook(context, session, now) || !mounted) return;
    session.removeListener(refresh);
    leavePage(context);
    session.refresh();
  }

  Future<void> menu([
    BuildContext? trigger,
    List<BookMenuDoor> doors = const [],
  ]) async {
    final d = displayOf(context);
    final entries = [
      ...doors,
      if (joins)
        (
          name: context.words.tidyAddToBook,
          icon: Icons.link,
          open: () => unawaited(join()),
        ),
      if (corrects case final recording?)
        (
          name: context.words.libraryChaptersCorrect,
          icon: Icons.format_list_numbered,
          open: () => unawaited(
            openChapterCorrections(context, widget.session, recording),
          ),
        ),
    ];
    final chosen = trigger != null && (d.mobile || d.couch)
        ? await showGlassPopover<Object>(
            trigger,
            dismiss: context.words.commonClose,
            origin: AlignmentDirectional.topEnd,
            width: d.couch ? 560 : MenuLook.widthOf(context),
            builder: (_) => BookActions(
              widget.session,
              now,
              compact: true,
              answers: answers,
              shared: shared,
              doors: entries,
            ),
          )
        : await showPanel<Object>(
            context,
            BookActions(widget.session, now, shared: shared, doors: entries),
          );
    if (!mounted) return;
    setState(() => menuRevision++);
    final tv = await followBookMenu(
      context,
      chosen,
      trigger: trigger != null && trigger.mounted ? trigger : null,
    );
    if (!mounted) return;
    if (tv == BookMenuResult.returned) {
      stopRereading();
      widget.session.removeListener(refresh);
      leavePage(context);
      widget.session.refresh();
    } else if (tv == BookMenuResult.finish) {
      await finishBook(context, widget.session, widget.book);
    } else if (tv is RemoteNow) {
      showRemote(context, widget.session, tv.id, tv.name);
    }
  }

  Future<void> select(int value) async {
    final d = displayOf(context);
    if (d.mobile && value != 0) {
      await showBookPanel<void>(
        context,
        CollectionChrome.carry(
          context,
          PhoneBookPanel(widget.session, value, () => view, section),
        ),
      );
      return;
    }
    if (value == tab) return;
    setState(() => tab = value);
    if (displayOf(context).mobile && scroll.hasClients) scroll.jumpTo(0);
  }

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    if (d.couch) {
      return CouchBook(
        widget.session,
        widget.book,
        view,
        read: (book) => widget.read(book, null),
        listen: widget.listen,
        section: (href) => go(now, href),
        more: (button, doors) => unawaited(menu(button, doors)),
        open: widget.open,
        retry: refresh,
        writer: widget.session.offline ? null : author,
        series: widget.session.offline ? null : showSeries,
      );
    }
    if (d.roomy && widget.navigation != null) return wide();
    final phone = d.mobile;
    final portrait = phone && !d.short;
    final status = portrait ? MediaQuery.paddingOf(context).top : 0.0;
    final topNavigation = !phone && widget.navigation != null;
    final phoneBar =
        phone &&
        widget.navigation != null &&
        MediaQuery.viewInsetsOf(context).bottom == 0;
    final safeBottom = MediaQuery.paddingOf(context).bottom;
    final gapBelowBar = d.short
        ? safeBottom + LandscapeDock.bottom
        : PortraitDock.floor(safeBottom);
    final clearance = phoneBar
        ? gapBelowBar +
              (d.short
                  ? 64
                  : widget.dock == null
                  ? 72
                  : 132)
        : 0.0;
    final page = Scaffold(
      body: BookLight(
        widget.session,
        now,
        dim: .08,
        navigation: phoneBar,
        detailsScroll: phone ? scroll : null,
        SafeArea(
          top: !portrait,
          bottom: !phoneBar,
          child: DockScroll(
            child: RidingTitles(
              child: Stack(
                fit: StackFit.expand,
                clipBehavior: Clip.none,
                children: [
                  Padding(
                    padding: EdgeInsets.only(
                      bottom: topNavigation && widget.dock != null
                          ? d.couch
                                ? 110
                                : 84
                          : 0,
                    ),
                    child: SpokenTurn(
                      1,
                      child: DockScroll.content(
                        Pending(
                          view,
                          (v) => d.short
                              ? sideways(v, clearance)
                              : ClearTop(
                                  enabled: portrait,
                                  clock: status,
                                  child: portrait
                                      ? onePage(v, status, clearance)
                                      : content(v, clearance),
                                ),
                          waiting: d.short
                              ? Measured(
                                  WideBookWaiting(
                                    widget.session,
                                    widget.book,
                                    above: kToolbarHeight,
                                    jacketKey: jacketKey,
                                  ),
                                )
                              : phone
                              ? SingleChildScrollView(
                                  physics: const NeverScrollableScrollPhysics(),
                                  padding: EdgeInsets.only(top: status),
                                  child: CoverStage(
                                    detail: true,
                                    art: linkedJacket(
                                      context,
                                      BookCover(
                                        widget.session,
                                        widget.book,
                                        d.coverHeight(context, detail: true),
                                        cut: CoverCut.whole,
                                        lifted: true,
                                        marked: false,
                                      ),
                                      key: jacketKey,
                                    ),
                                    introduction: PhoneCoverTitle(
                                      widget.book.title,
                                    ),
                                    actions: const Center(
                                      child:
                                          CircularProgressIndicator.adaptive(),
                                    ),
                                  ),
                                )
                              : null,
                          retry: refresh,
                        ),
                      ),
                    ),
                  ),
                  if (phone)
                    Positioned(
                      top: status,
                      left: 16,
                      right: 16,
                      height: kToolbarHeight,
                      child: SpokenTurn(
                        0,
                        child: BarRow(
                          height: kToolbarHeight,
                          gap: 12,
                          leading: BookRoute.tools(
                            context,
                            GlassSurface(
                              overArtwork: true,
                              child: circle(
                                context.words.commonBack,
                                Icons.arrow_back_ios_new,
                                () => Navigator.pop(context),
                                flat: true,
                              ),
                            ),
                          ),
                          title: BookRoute.tools(
                            context,
                            BesideGlass(
                              ArrivingTitle(
                                under:
                                    ClearTop.status(context) + kToolbarHeight,
                                SmallTitle(now.title),
                              ),
                            ),
                          ),
                          trailing: BookRoute.tools(
                            context,
                            PhoneBookTools(menu, () => select(2)),
                          ),
                        ),
                      ),
                    ),
                  if (topNavigation)
                    Positioned(
                      top: d.browserTools ? (d.browserBarHeight - 52) / 2 : 4,
                      left: 72,
                      right: 72,
                      child: SpokenTurn(
                        .1,
                        child: Center(
                          child: Builder(builder: widget.navigation!),
                        ),
                      ),
                    ),
                  if (topNavigation &&
                      widget.dock != null &&
                      MediaQuery.viewInsetsOf(context).bottom == 0)
                    Positioned(
                      left: 16,
                      right: 16,
                      bottom: 10,
                      child: Center(
                        child: ConstrainedBox(
                          constraints: const BoxConstraints(maxWidth: 690),
                          child: SpokenTurn(
                            2,
                            child: BookRoute.bar(context, widget.dock!),
                          ),
                        ),
                      ),
                    ),
                  if (!d.couch && !phone) ...[
                    Positioned(
                      left: 16,
                      top: d.browserTools ? (d.browserBarHeight - 44) / 2 : 6,
                      child: SpokenTurn(
                        0,
                        child: BookRoute.tools(
                          context,
                          BesideGlass(
                            circle(
                              context.words.commonBack,
                              Icons.arrow_back_ios_new,
                              () => Navigator.pop(context),
                            ),
                          ),
                        ),
                      ),
                    ),
                    Positioned(
                      top: d.browserTools ? (d.browserBarHeight - 44) / 2 : 6,
                      right: 16,
                      child: SpokenTurn(.2, child: moreButton()),
                    ),
                  ],
                  if (phoneBar)
                    Positioned(
                      left: d.short ? UiEdge.page : PortraitDock.edge(d.w),
                      right: d.short ? UiEdge.page : PortraitDock.edge(d.w),
                      bottom: gapBelowBar,
                      child: SpokenTurn(
                        2,
                        child: Builder(
                          builder: (c) => BookRoute.bar(
                            c,
                            NestedPhoneBar(
                              widget.session,
                              widget.navigation!(c),
                              widget.dock,
                            ),
                          ),
                        ),
                      ),
                    ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
    return d.browserTools
        ? DesktopEscape(dismiss: () => Navigator.maybePop(context), child: page)
        : page;
  }

  Widget wide() {
    final session = widget.session;
    return WideBook(
      session,
      now,
      view,
      scroll: scroll,
      nav: widget.navigation!(context),
      held: switch (widget.dock) {
        final dock? => BookRoute.bar(context, dock),
        null => null,
      },
      jacketKey: jacketKey,
      tools: PhoneBookTools(menu, () => select(2)),
      whole: wholeSynopsis,
      showWhole: () => setState(() => wholeSynopsis = true),
      writer: session.offline ? null : author,
      read: (book) => widget.read(book, null),
      listen: widget.listen,
      notes: () => unawaited(select(1)),
      retry: refresh,
      chapters: chapters,
      beside: beside,
    );
  }

  Widget sideways(Details v, double clearance) => Measured(
    WideBookPage(
      widget.session,
      v,
      scroll: scroll,
      above: kToolbarHeight,
      below: 24 + clearance,
      whole: wholeSynopsis,
      showWhole: () => setState(() => wholeSynopsis = true),
      jacketKey: jacketKey,
      writer: widget.session.offline ? null : author,
      read: (book) => widget.read(book, null),
      listen: widget.listen,
      notes: () => unawaited(select(1)),
      chapters: chapters,
      beside: beside,
    ),
  );

  Widget chapters(Details v) => v.unavailable
      ? const SliverToBoxAdapter()
      : PhoneChapters(
          v,
          (href) => go(v.book, href),
          preparing: preparing(v),
          heading: BookTabs(v, 0, select, 0),
          whole: wholeChapters,
          showWhole: () => setState(() => wholeChapters = true),
        );

  List<Widget> beside(Details v) {
    final session = widget.session;
    return [
      ...copies(v),
      if (!session.offline)
        PhoneFilmsOfBook(
          session,
          v.book.id,
          widget.open,
          around: const EdgeInsets.only(bottom: WideBookPage.apart),
        ),
      if (booksIn(v.series, 'books') case final series when series.isNotEmpty)
        BookShelf(
          session,
          (
            title:
                v.seriesLine(context.words, short: true) ??
                v.series['name'] as String? ??
                context.words.librarySeries,
            builtIn: null,
            books: series,
            reason: null,
          ),
          widget.open,
          seeAll: session.offline ? null : showSeries(v),
          seriesBook: v.book.id,
          fromEdge: true,
        ),
      if (!v.unavailable)
        Builder(
          builder: (context) => Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              FrontHeading(context.words.libraryDetails),
              Padding(
                padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
                child: section(context, v, 2, told: true),
              ),
            ],
          ),
        ),
    ];
  }

  Widget section(
    BuildContext source,
    Details v,
    int selected, {
    bool told = false,
  }) {
    final session = widget.session;
    if (selected == 1) {
      return BookNotes(v, (note) {
        final anchor = note['href'] as String;
        final quote = note['quote'] as String?;
        widget.read(
          v.book,
          anchor,
          session.api.isDisplay && quote != null
              ? ReaderCitation(v.book.id, anchor, quote)
              : null,
        );
      });
    }
    if (displayOf(source).couch) return BookGuide(v);
    final id = v.series['id'];
    final kept =
        v.canRead &&
            !v.book.recorded &&
            v.book.loan == null &&
            session.downloads != null
        ? KeepBook(
            session.downloads!,
            v.book,
            keep: answers.keep,
            look: told ? KeepLook.card : KeepLook.phone,
            key: ValueKey((v.book.id, menuRevision)),
          )
        : null;
    final downloads = session.downloads;
    final keeps =
        downloads != null &&
            v.book.loan == null &&
            (v.book.recording?.playable ?? false)
        ? KeepRecording(
            downloads,
            v.book,
            keep: answers.heard,
            look: told ? KeepLook.card : KeepLook.phone,
            key: ValueKey(('heard', v.book.id)),
          )
        : null;
    final parts = [
      if (!told) ...[?kept, ?keeps],
      BookInformation(
        v,
        told: told,
        writer: (name) => author(name, source),
        series: id == null || session.offline
            ? null
            : () => showGroup(
                source,
                session,
                widget.open,
                GroupType.series,
                providerId(id),
              ),
      ),
      if (told) ...[?kept, ?keeps],
      if (!told) ...matched(v, source),
      if (!v.book.recorded &&
          !session.api.isDisplay &&
          !session.offline &&
          v.book.loan == null &&
          !v.unavailable &&
          session.reader.permissions['download'] != false)
        OriginalFile(session.api, v.book),
      if (v.enrichments.isNotEmpty) BookGuide(v),
      if (told) ...matched(v, source),
    ];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        for (final (i, part) in parts.indexed)
          SpaceAbove(
            i == 0 ? 0 : 28,
            part,
            key: part.key ?? ValueKey(part.runtimeType),
          ),
      ],
    );
  }

  List<Widget> matched(Details v, BuildContext source) {
    final session = widget.session;
    return [
      if (v.opens &&
          v.book.loan == null &&
          !session.offline &&
          !session.api.isDisplay &&
          displayOf(source).mobile)
        switch (v.book.recording) {
          final copy? when copy.alone => BookMusicRow(
            session,
            copy.id,
            heard: [
              for (final part in v.sections)
                (href: part['href'] as String, title: part['title'] as String?),
            ],
          ),
          _ => BookMusicRow(session, v.book.id),
        },
      if (v.book.loan == null &&
          !session.offline &&
          !session.api.isDisplay &&
          displayOf(source).mobile)
        BookFilmRow(session, v.book),
    ];
  }

  List<Widget> copies(Details v) => [
    if (v.copies.isNotEmpty && !widget.session.offline)
      Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          FrontHeading(context.words.libraryCopiesTitle),
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
            child: BookCopies(
              widget.session.api,
              v.book,
              v.copies,
              () => widget.read(v.book, null),
            ),
          ),
        ],
      ),
  ];

  Widget moreButton() => Builder(
    builder: (anchor) => GlassSurface(
      child: circle(
        context.words.clientBookActions,
        Icons.more_horiz,
        () => menu(anchor),
        flat: true,
        menu: true,
      ),
    ),
  );

  VoidCallback? showSeries(Details v) => switch (v.series['id']) {
    null => null,
    final id => () => showGroup(
      context,
      widget.session,
      widget.open,
      GroupType.series,
      providerId(id),
    ),
  };

  Widget onePage(Details v, double status, double clearance) {
    final session = widget.session;
    final series = booksIn(v.series, 'books');
    final openSeries = session.offline ? null : showSeries(v);
    return CustomScrollView(
      controller: scroll,
      slivers: [
        SliverToBoxAdapter(
          child: Padding(
            padding: EdgeInsets.only(top: status),
            child: BookHeading(
              session,
              v,
              tab: 0,
              jacketKey: jacketKey,
              docked: clearance > 0 && widget.dock?.listeningBook == v.book.id,
              read: () => widget.read(v.book, null),
              listen: () => widget.listen(v.book),
              more: menu,
              showChapters: () => select(0),
              notes: () => unawaited(select(1)),
              writer: session.offline ? null : author,
              series: openSeries,
            ),
          ),
        ),
        SliverToBoxAdapter(
          child: BookSynopsis(
            v,
            whole: wholeSynopsis,
            showWhole: () => setState(() => wholeSynopsis = true),
          ),
        ),
        chapters(v),
        for (final part in copies(v))
          SliverToBoxAdapter(
            child: Padding(
              padding: const EdgeInsets.only(top: 28),
              child: part,
            ),
          ),
        if (!session.offline)
          SliverToBoxAdapter(
            child: PhoneFilmsOfBook(session, v.book.id, widget.open),
          ),
        if (series.isNotEmpty)
          SliverToBoxAdapter(
            child: Padding(
              padding: const EdgeInsets.only(top: 28),
              child: BookShelf(
                session,
                (
                  title:
                      v.seriesLine(context.words, short: true) ??
                      v.series['name'] as String? ??
                      context.words.librarySeries,
                  builtIn: null,
                  books: series,
                  reason: null,
                ),
                widget.open,
                seeAll: openSeries,
                seriesBook: v.book.id,
              ),
            ),
          ),
        if (!session.offline)
          SliverToBoxAdapter(
            child: Padding(
              padding: const EdgeInsets.all(20),
              child: PluginSurface(
                PluginViews(session.api, PluginSlot.details, book: v.book.id),
              ),
            ),
          ),
        SliverToBoxAdapter(child: gap(24 + clearance)),
      ],
    );
  }

  Widget content(Details v, double clearance) {
    final d = displayOf(context);
    final double inset = d.mobile
        ? 20
        : d.couch
        ? 16
        : d.browserTools
        ? d.discoveryEdge
        : 40;
    final session = widget.session;
    final series = booksIn(v.series, 'books');
    final openSeries = session.offline ? null : showSeries(v);
    final selected = d.couch && tab == 2 && v.enrichments.isEmpty ? 0 : tab;
    Widget column(Widget child) => Padding(
      padding: EdgeInsets.symmetric(horizontal: inset),
      child: Align(
        alignment: Alignment.centerLeft,
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 760),
          child: child,
        ),
      ),
    );
    return SingleChildScrollView(
      controller: scroll,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          BookHeading(
            session,
            v,
            tab: selected,
            jacketKey: jacketKey,
            docked:
                (d.panelLayout || d.mobile && clearance > 0) &&
                widget.dock?.listeningBook == v.book.id,
            read: () => widget.read(v.book, null),
            listen: () => widget.listen(v.book),
            more: menu,
            showChapters: () => select(0),
            notes: () => unawaited(select(1)),
            writer: session.offline ? null : author,
            series: openSeries,
          ),
          gap(6),
          if (selected != 0) ...[BookTabs(v, selected, select, inset), gap(16)],
          if (selected == 0)
            BookChapters(
              v,
              inset,
              (href) => go(v.book, href),
              preparing: preparing(v),
              heading: BookTabs(v, selected, select, 0),
            )
          else
            column(section(context, v, selected)),
          if ((selected == 0 || d.couch) && series.isNotEmpty) ...[
            gap(d.mobile ? 24 : 28),
            BookShelf(
              session,
              (
                title: context.words.libraryBookSeriesBooks(
                  series.length,
                  v.series['name'],
                  series.length,
                ),
                builtIn: null,
                books: series,
                reason: null,
              ),
              widget.open,
              seeAll: openSeries,
              seriesBook: v.book.id,
            ),
          ],
          if (!session.offline)
            Padding(
              padding: EdgeInsets.all(inset),
              child: PluginSurface(
                PluginViews(session.api, PluginSlot.details, book: v.book.id),
              ),
            ),
          gap(d.couch ? 60 : 24 + clearance),
        ],
      ),
    );
  }
}
