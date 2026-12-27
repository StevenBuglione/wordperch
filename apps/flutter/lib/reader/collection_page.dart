import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoPageRoute;
import 'package:material_ui/material_ui.dart';

import '../data/browse.dart';
import '../data/catalog.dart';
import '../kit.dart';
import '../ui/clear_top.dart';
import '../ui/riding_title.dart';
import '../ui/small_title.dart';
import '../ui/wp_glyph.dart';
import 'artwork.dart';
import 'book_labels.dart';
import 'collection_chrome.dart';
import 'collection_filter.dart';
import 'collection_sheet.dart';
import 'components.dart';
import 'cover_grid.dart';
import 'front/group_page.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'phone_collection.dart';
import 'phone_collection_light.dart';
import 'rereads.dart';
import 'shelves.dart';
import 'tab_places.dart';
import 'volume_row.dart';

Future<void> showGroup(
  BuildContext context,
  LibrarySession session,
  BookAction open,
  GroupType type,
  String id, {
  ReaderLocation? restored,
  WidgetBuilder? bar,
}) {
  final d = displayOf(context);
  final content = Builder(
    builder: (context) {
      final now = displayOf(context);
      return now.couch || now.mobile
          ? FrontGroup(session, open, type, id)
          : CollectionPage(session, open, type, id, sheet: d.sidePanels);
    },
  );
  final page = CollectionDock.browse(context, content, bar: bar);
  final location =
      restored ??
      ReaderLocation([
        'shelf',
        type.name,
        id,
      ], type == GroupType.author ? 'Author' : 'Series');
  if (d.sidePanels) {
    return showCollectionSheet(context, page, location);
  }
  if (!d.mobile || restored != null) {
    return showPage<void>(context, page, location: location);
  }
  final settings = RouteSettings(arguments: location);
  final staying = StayingPage(page);
  final route = MediaQuery.disableAnimationsOf(context)
      ? PageRouteBuilder<void>(
          settings: settings,
          transitionDuration: Duration.zero,
          reverseTransitionDuration: Duration.zero,
          pageBuilder: (_, _, _) => staying,
        )
      : CupertinoPageRoute<void>(
          settings: settings,
          allowSnapshotting: false,
          builder: (_) => staying,
        );
  return Navigator.of(context).push<void>(route);
}

class CollectionPage extends StatefulWidget {
  const CollectionPage(
    this.session,
    this.open,
    this.type,
    this.id, {
    this.sheet = false,
    super.key,
  });
  final LibrarySession session;
  final BookAction open;
  final GroupType type;
  final String id;
  final bool sheet;
  @override
  State<CollectionPage> createState() => _CollectionPage();
}

class _CollectionPage extends State<CollectionPage>
    with Rereads<CollectionPage> {
  @override
  LibrarySession get source => widget.session;
  @override
  void reread() => refresh();

  late Future<CollectionDetail> request;
  String? language;
  bool get series => widget.type == GroupType.series;
  final filter = TextEditingController();
  final filterFocus = FocusNode();
  final scroll = ScrollController();
  String? volumeSource;

  void openBook(CatalogBook book, {bool fromRow = false}) {
    filterFocus.unfocus();
    final source = fromRow ? book.id : null;
    if (source != volumeSource) setState(() => volumeSource = source);
    widget.open(book);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final now = Localizations.localeOf(context).languageCode;
    if (now == language) return;
    language = now;
    request = fetch();
  }

  Future<CollectionDetail> fetch() =>
      widget.session.browse.group(widget.type, widget.id, language: language);
  void refresh() => setState(() {
    request = orKept(fetch(), request);
  });
  @override
  void dispose() {
    scroll.dispose();
    filterFocus.dispose();
    filter.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final status = MediaQuery.paddingOf(context).top;
    final d = displayOf(context);
    final title = series
        ? context.words.appTabSeries
        : context.words.librarySortAuthor;
    final touch = d.mobile || widget.sheet;
    final portrait = d.mobile && !d.short;
    final inset = portrait
        ? 20.0
        : widget.sheet
        ? libraryInset(context)
        : d.inset;
    final page = Pending(request, (group) {
      final q = filter.text.toLowerCase().trim();
      final all = group.books;
      final visible = q.isEmpty
          ? all
          : all
                .where(
                  (b) =>
                      b.title.toLowerCase().contains(q) ||
                      b.series?.toLowerCase().contains(q) == true,
                )
                .toList();
      final next = group.next;
      final ongoing = {
        for (final book in all)
          if (book.status == 'reading') book.id: book,
      };
      final reading = touch
          ? widget.session.readingOrder
                    .map((id) => ongoing[id])
                    .nonNulls
                    .firstOrNull ??
                ongoing.values.firstOrNull
          : ongoing.values.firstOrNull;
      Future<void> visit(GroupType type, String id) {
        filterFocus.unfocus();
        return showGroup(context, widget.session, widget.open, type, id);
      }

      final target = portrait ? reading ?? next : next ?? reading;
      final focus = target ?? all.firstOrNull;
      final seriesIds = <String, String>{
        for (final b in all)
          if (b.seriesId != null && b.series != null) b.seriesId!: b.series!,
      };
      final heading = PhoneCollectionHeading(
        widget.session,
        group,
        target,
        openBook,
        (id) => visit(GroupType.author, id),
      );
      final list = CustomScrollView(
        controller: portrait ? scroll : null,
        key: PageStorageKey((widget.type, widget.id)),
        keyboardDismissBehavior: touch
            ? ScrollViewKeyboardDismissBehavior.onDrag
            : ScrollViewKeyboardDismissBehavior.manual,
        slivers: [
          if (portrait) ...[
            SliverToBoxAdapter(
              child: SafeArea(
                bottom: false,
                child: HeroMode(enabled: volumeSource == null, child: heading),
              ),
            ),
            if (series)
              SliverToBoxAdapter(
                child: Padding(
                  padding: EdgeInsets.fromLTRB(inset, 18, inset, 6),
                  child: Semantics(
                    header: true,
                    child: text(
                      context.words.libraryBooks,
                      26,
                      book: !displayOf(context).mobile,
                      bold: true,
                      phone: PhoneText.heading,
                    ),
                  ),
                ),
              ),
          ] else if (touch)
            SliverToBoxAdapter(child: heading)
          else
            SliverToBoxAdapter(
              child: Center(
                child: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 880),
                  child: Padding(
                    padding: EdgeInsets.fromLTRB(d.inset, 16, d.inset, 18),
                    child: Column(
                      children: [
                        if (focus != null) ...[
                          Press(
                            'Details for ${focus.title}',
                            () => widget.open(focus),
                            BookCover(
                              widget.session,
                              focus,
                              d.couch ? 310 : 214,
                            ),
                            radius: 12,
                          ),
                          gap(24),
                        ],
                        text(
                          group.name,
                          d.couch
                              ? 52
                              : d.mobile
                              ? 28
                              : 44,
                          book: !d.mobile,
                          weight: d.mobile ? FontWeight.w700 : null,
                          tracking: d.mobile ? -.85 : 0,
                          align: TextAlign.center,
                        ),
                        if (group.author case final String writer)
                          TextButton(
                            onPressed: group.authorId == null
                                ? null
                                : () => showGroup(
                                    context,
                                    widget.session,
                                    widget.open,
                                    GroupType.author,
                                    group.authorId!,
                                  ),
                            child: d.mobile
                                ? text(writer, 17, tracking: -.4, lines: 1)
                                : Text(writer),
                          ),
                        gap(8),
                        text(
                          '${group.read} of ${all.length + group.missing.length} read',
                          d.couch ? 24 : 17,
                          color: Tones.of(context).coverCaption,
                        ),
                        if (next != null || reading != null) ...[
                          gap(16),
                          action(
                            (next ?? reading)!.status == 'reading'
                                ? continues(context.words, (next ?? reading)!)
                                : context.words.clientReadNext,
                            Icons.menu_book,
                            () => widget.open((next ?? reading)!),
                            primary: true,
                            tv: d.couch,
                            first: d.couch,
                          ),
                          gap(12),
                          text(
                            (next ?? reading)!.title,
                            18,
                            lines: 2,
                            align: TextAlign.center,
                            phone: PhoneText.body,
                          ),
                        ],
                        if (group.missing.isNotEmpty) ...[
                          gap(12),
                          text(
                            'Missing from your library · ${group.missing.join(', ')}',
                            16,
                            align: TextAlign.center,
                            color: muted,
                          ),
                        ],
                        if (group.summary case final String about
                            when about.isNotEmpty) ...[
                          gap(18),
                          text(
                            about,
                            19,
                            book: !displayOf(context).mobile,
                            height: 1.45,
                            phone: PhoneText.body,
                          ),
                        ],
                      ],
                    ),
                  ),
                ),
              ),
            ),
          if (!touch && !series && seriesIds.isNotEmpty)
            SliverToBoxAdapter(
              child: Padding(
                padding: const EdgeInsets.only(bottom: 14),
                child: SizedBox(
                  height: 56,
                  child: ListView.separated(
                    key: const PageStorageKey('collection-series'),
                    scrollDirection: Axis.horizontal,
                    padding: EdgeInsets.symmetric(horizontal: d.inset),
                    itemCount: seriesIds.length,
                    separatorBuilder: (_, _) => gap(10),
                    itemBuilder: (c, i) {
                      final entry = seriesIds.entries.elementAt(i);
                      return Center(
                        child: action(
                          entry.value,
                          Icons.auto_awesome_motion_outlined,
                          () => showGroup(
                            context,
                            widget.session,
                            widget.open,
                            GroupType.series,
                            entry.key,
                          ),
                        ),
                      );
                    },
                  ),
                ),
              ),
            ),
          if (portrait && all.length > 12)
            SliverToBoxAdapter(
              child: PhoneCollectionFilter(
                filter,
                filterFocus,
                () => setState(() {}),
              ),
            )
          else if (all.length > 12)
            SliverToBoxAdapter(
              child: Padding(
                padding: EdgeInsets.fromLTRB(inset, 0, inset, 20),
                child: TextField(
                  controller: filter,
                  onChanged: (_) => setState(() {}),
                  decoration: InputDecoration(
                    prefixIcon: const WpGlyph(Icons.search),
                    hintText: context.words.clientFindATitle,
                    filled: touch ? true : null,
                    fillColor: touch ? Tones.of(context).raised : null,
                    border: touch
                        ? const OutlineInputBorder(
                            borderSide: BorderSide.none,
                            borderRadius: BorderRadius.all(Radius.circular(36)),
                          )
                        : null,
                    suffixIcon: touch && q.isNotEmpty
                        ? circle(
                            context.words.notesClearSearch,
                            Icons.cancel,
                            () => setState(filter.clear),
                            flat: true,
                          )
                        : null,
                  ),
                ),
              ),
            ),
          if (visible.isEmpty)
            SliverToBoxAdapter(child: Notice(context.words.clientNoTitlesFound))
          else if (series)
            SliverPadding(
              padding: EdgeInsets.symmetric(horizontal: inset),
              sliver: SliverList.separated(
                itemCount: visible.length,
                separatorBuilder: (context, i) => portrait
                    ? Divider(
                        height: 1,
                        thickness: .5,
                        indent: 66,
                        color: Tones.of(context).ink.withValues(alpha: .18),
                      )
                    : const SizedBox.shrink(),
                itemBuilder: (c, i) => VolumeRow(
                  widget.session,
                  visible[i],
                  portrait
                      ? (book) => openBook(book, fromRow: true)
                      : widget.open,
                  visible[i] == next,
                  linked: portrait && volumeSource == visible[i].id,
                  active: portrait && visible[i] == reading,
                ),
              ),
            )
          else if (touch && seriesIds.isNotEmpty)
            AuthorShelves(
              widget.session,
              visible,
              openBook,
              (id) => visit(GroupType.series, id),
              compactJackets: all.length > 12,
            )
          else
            CoverGrid(widget.session, visible, openBook),
          SliverToBoxAdapter(
            child: Column(
              children: [
                gap(CollectionChrome.of(context) == null ? 40 : 6),
                const CollectionClearance(),
              ],
            ),
          ),
        ],
      );
      if (portrait) {
        return PhoneCollectionLight(
          session: widget.session,
          focus: focus,
          series: series,
          scroll: scroll,
          child: ClearTop(clock: status, child: list),
        );
      }
      return BookLight(
        widget.session,
        focus,
        touch ? SafeArea(bottom: !d.mobile, child: list) : list,
        dim: widget.sheet
            ? .21
            : touch
            ? .08
            : .32,
      );
    }, retry: refresh);
    if (!touch) return Subpage(title, page);
    return RidingTitles(
      child: Scaffold(
        backgroundColor: portrait ? Tones.of(context).canvas : null,
        extendBodyBehindAppBar: true,
        appBar: AppBar(
          leadingWidth: 76,
          leading: Navigator.canPop(context)
              ? Center(
                  child: GlassSurface(
                    overArtwork: true,
                    child: circle(
                      context.words.commonBack,
                      Icons.arrow_back_ios_new,
                      () => Navigator.maybePop(context),
                      flat: true,
                    ),
                  ),
                )
              : null,
          centerTitle: true,
          actions: portrait
              ? [
                  FutureBuilder(
                    future: request,
                    builder: (context, snapshot) {
                      final count = snapshot.data?.books.length ?? 0;
                      if (count <= 12) return const SizedBox.shrink();
                      return ReturnToFilter(scroll, filterFocus);
                    },
                  ),
                ]
              : null,
          scrolledUnderElevation: 0,
          clipBehavior: Clip.none,
          backgroundColor: Colors.transparent,
          title: portrait
              ? FutureBuilder(
                  future: request,
                  builder: (context, snapshot) {
                    final group = snapshot.data;
                    if (group == null) return const SizedBox.shrink();
                    if (series || !compactByline(context, group)) {
                      return ArrivingTitle(
                        under: ClearTop.status(context) + kToolbarHeight,
                        SmallTitle(group.name),
                      );
                    }
                    return text(
                      group.name,
                      22,
                      book: !displayOf(context).mobile,
                      weight: displayOf(context).mobile
                          ? FontWeight.w600
                          : FontWeight.w700,
                      lines: 1,
                      phone: PhoneText.body,
                    );
                  },
                )
              : text(title, 17, bold: true, tracking: -.25, lines: 1),
        ),
        body: page,
      ),
    );
  }
}
