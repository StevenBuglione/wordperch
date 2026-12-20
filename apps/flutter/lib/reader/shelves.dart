import 'package:flutter/material.dart';

import '../data/api.dart';
import '../data/catalog.dart';
import '../data/discovery.dart';
import '../domain/home_rows.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'artwork.dart';
import 'catch_up.dart';
import 'collections/arrange.dart';
import 'collections/shelf_index.dart';
import 'components.dart';
import 'cover_grid.dart';
import 'cover_stage.dart';
import 'device_style.dart';
import 'home_hero.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'on_tv.dart';
import 'phone_library_notice.dart';
import 'plugins/views.dart';

typedef BookAction = void Function(CatalogBook book);

class DiscoveryView extends StatelessWidget {
  const DiscoveryView(
    this.session,
    this.details,
    this.read,
    this.library,
    this.notebook,
    this.ask, {
    required this.listen,
    this.resume,
    this.listeningBook,
    this.scroll,
    super.key,
  });
  final LibrarySession session;
  final BookAction details, read, listen;
  final VoidCallback library;
  final OpenStudyNote notebook;
  final AskFromBook ask;
  final FocusNode? resume;
  final String? listeningBook;
  final ScrollController? scroll;
  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: session,
    builder: (c, _) => Pending(
      session.home,
      (home) {
        final d = displayOf(context), book = home.featured;
        final rows =
            StyleScope.of(context)?.settings.homeRows ?? HomeRows.read(null);
        if (!home.hasBooks) {
          if (d.mobile) return PhoneHomeStatus(session, home: home);
          return Notice(
            home.noLibrary
                ? context.words.clientThisAccountHasNoLibraryAccess
                : home.offline
                ? context.words.clientYourLibraryIsOffline
                : context.words.clientYourLibraryIsEmpty,
            retry: session.refresh,
          );
        }
        return RefreshIndicator(
          onRefresh: () async {
            session.refresh();
            try {
              await session.home;
            } on ApiFailure catch (_) {}
          },
          child: ListView(
            key: const PageStorageKey('discovery'),
            controller: scroll,
            physics: const AlwaysScrollableScrollPhysics(),
            children: [
              if (d.mobile) const PhoneHomeTitle(),
              if (home.offline)
                ListTile(
                  leading: const WpGlyph(Icons.cloud_off),
                  title: Text(context.words.clientLibraryOffline),
                ),
              if (book != null)
                HomeHero(
                  session,
                  book,
                  () => details(book),
                  home.canRead ? () => read(book) : null,
                  listen: home.canRead ? () => listen(book) : null,
                  passage: home.passage,
                  source: home.passageChapter,
                  resume: resume,
                  docked:
                      d.touchTools &&
                      listeningBook == book.id &&
                      MediaQuery.viewInsetsOf(context).bottom == 0,
                )
              else
                Padding(
                  padding: EdgeInsets.fromLTRB(d.inset, 28, d.inset, 16),
                  child: text(
                    context.words.clientYourLibrary,
                    d.couch ? 54 : 34,
                    book: true,
                  ),
                ),
              if (!session.api.isDisplay) OnTv(session),
              for (final group in rows.layout)
                if (group == 'catchup' && book != null && !session.offline)
                  CatchUp(
                    session,
                    home,
                    book,
                    notebook,
                    ask,
                    key: ValueKey(('catchup', book.id)),
                  )
                else if (group == 'personal' && !session.offline)
                  FutureBuilder(
                    key: const ValueKey('personal'),
                    future: session.personal(StyleScope.pace(context).wpm),
                    builder: (context, snapshot) => Column(
                      children: [
                        if (snapshot.hasData)
                          for (final item in snapshot.data!.entries)
                            BookShelf(
                              session,
                              item.value,
                              details,
                              key: ValueKey(item.key),
                              seeAll: d.couch
                                  ? null
                                  : () => openShelf(
                                      context,
                                      session,
                                      details,
                                      item.key,
                                      item.value.title,
                                    ),
                            ),
                      ],
                    ),
                  )
                else
                  for (final (index, row)
                      in (home.groups[group] ?? const <BookRow>[]).indexed)
                    BookShelf(
                      session,
                      row,
                      details,
                      key: ValueKey((group, index)),
                      upNext: group == 'upnext',
                      linkJackets:
                          (d.touchTools && !d.short) && row.builtIn == 'also',
                      seeAll: group == 'recent' && !d.couch
                          ? library
                          : (d.touchTools && !d.short) && row.builtIn == 'also'
                          ? () => showPage<void>(
                              context,
                              Subpage(
                                context.words.libraryContinueReadingHeading,
                                CustomScrollView(
                                  slivers: [
                                    const SliverToBoxAdapter(
                                      child: SizedBox(height: 16),
                                    ),
                                    CoverGrid(session, row.books, details),
                                  ],
                                ),
                              ),
                              allowSnapshotting: false,
                            )
                          : null,
                    ),
              if (d.couch && !session.offline)
                PluginSurface(PluginViews(session.api, PluginSlot.home)),
              gap(d.mobile ? 148 : 108),
            ],
          ),
        );
      },
      retry: session.refresh,
      waiting: displayOf(context).mobile ? PhoneHomeStatus(session) : null,
      failure: displayOf(context).mobile
          ? (e) => e is ApiFailure && e.unavailable
                ? PhoneHomeStatus(session, failed: true)
                : Notice(humanError(e), retry: session.refresh)
          : null,
    ),
  );
}

class BookShelf extends StatefulWidget {
  const BookShelf(
    this.session,
    this.row,
    this.open, {
    super.key,
    this.upNext = false,
    this.flush = false,
    this.searchInset,
    this.linkJackets = false,
    this.authorShelf = false,
    this.seeAll,
    this.seriesBook,
    this.doubleRow = false,
  });
  final bool upNext, flush, linkJackets, authorShelf;
  final double? searchInset;
  final VoidCallback? seeAll;
  final String? seriesBook;
  final bool doubleRow;
  final LibrarySession session;
  final BookRow row;
  final BookAction open;
  @override
  State<BookShelf> createState() => _BookShelf();
}

class _BookShelf extends State<BookShelf> {
  final scroll = ScrollController();
  @override
  void dispose() {
    scroll.dispose();
    super.dispose();
  }

  void move(int direction) {
    if (!scroll.hasClients) return;
    final target =
        (scroll.offset + direction * scroll.position.viewportDimension * .78)
            .clamp(0.0, scroll.position.maxScrollExtent);
    final duration = motion(context, 335);
    if (duration == Duration.zero) {
      scroll.jumpTo(target);
    } else {
      scroll.animateTo(target, duration: duration, curve: curve);
    }
  }

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context), row = widget.row;
    final search = widget.searchInset != null;
    final headingLink =
        d.touchTools &&
        (!d.short || widget.seriesBook == null) &&
        !widget.upNext;
    final phone = d.mobile && !d.short;
    final height = widget.authorShelf && d.landscapeTablet
        ? (d.h * .30).clamp(168.0, 204.0)
        : widget.authorShelf && row.books.length > 2
        ? (d.w * .286).clamp(96, 152) / .675
        : search && !d.short
        ? (d.w * .368).clamp(114, 170) / .675
        : d.shelfHeight;
    final edge = widget.searchInset ?? (widget.flush ? 0.0 : d.discoveryEdge);
    final scale = MediaQuery.textScalerOf(context);
    final labelSize = d.couch
        ? 23.0
        : phone || d.tabletTools
        ? 17.0
        : 15.0;
    final caption = widget.seriesBook != null
        ? 0.0
        : scale.scale(labelSize) * 2.85 + 12;
    final arrows =
        d.wide &&
        !d.touchTools &&
        !d.couch &&
        (height * .675 + 18) * row.books.length > d.w - edge * 2;
    Widget tile(BuildContext c, int i) {
      final book = row.books[i];
      final byline = widget.authorShelf
          ? [
              if (book.series != null && book.number != null)
                context.words.libraryVolumeNumber(
                  book.number.toString().replaceFirst(RegExp(r'\.0$'), ''),
                ),
              ?book.year?.toString(),
            ].join(' · ')
          : book.author;
      if (widget.seriesBook != null) {
        final selected = widget.seriesBook == book.id;
        final child = Stack(
          children: [
            BookCover(widget.session, book, height),
            if (selected)
              const Positioned.fill(
                child: ColoredBox(color: Color(0x59000000)),
              ),
            Positioned(
              left: 6,
              bottom: 6,
              child: Container(
                padding: const EdgeInsets.symmetric(horizontal: 9, vertical: 4),
                decoration: pane(fill: Colors.black87),
                child: Text('${i + 1}', style: type(d.couch ? 24 : 14)),
              ),
            ),
          ],
        );
        return Semantics(
          selected: selected,
          child: selected
              ? child
              : Press(book.title, () => widget.open(book), child, radius: 10),
        );
      }
      return Press(
        book.title,
        () => widget.open(book),
        SizedBox(
          width: height * .675,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Stack(
                children: [
                  if (widget.linkJackets)
                    linkedJacket(
                      context,
                      BookCover(widget.session, book, height),
                    )
                  else
                    BookCover(widget.session, book, height),
                  if (book.percent > 0 && row.builtIn == 'also')
                    Positioned(
                      left: phone ? 9 : 0,
                      right: phone ? 9 : 0,
                      bottom: phone ? 9 : 0,
                      child: DecoratedBox(
                        decoration: BoxDecoration(
                          borderRadius: BorderRadius.circular(4),
                          boxShadow: phone
                              ? const [
                                  BoxShadow(
                                    color: Colors.black45,
                                    blurRadius: 6,
                                  ),
                                ]
                              : null,
                        ),
                        child: LinearProgressIndicator(
                          value: (book.percent / 100).clamp(0.0, 1.0),
                          backgroundColor: Colors.black54,
                          color: Colors.white,
                          borderRadius: phone ? BorderRadius.circular(4) : null,
                        ),
                      ),
                    ),
                ],
              ),
              gap(8),
              text(
                book.title,
                labelSize,
                weight: phone || d.tabletTools
                    ? FontWeight.w400
                    : FontWeight.w600,
                lines: 1,
                tracking: -.25,
              ),
              if (byline != null && byline.isNotEmpty)
                text(
                  byline,
                  widget.authorShelf ? 14 : labelSize - 1,
                  tracking: widget.authorShelf ? -.2 : 0,
                  color: muted,
                  lines: 1,
                ),
            ],
          ),
        ),
        radius: 10,
      );
    }

    final two = widget.doubleRow && phone && row.books.length > 4;
    final pad = EdgeInsets.fromLTRB(
      edge,
      phone && headingLink && widget.seeAll != null ? 6 : 15,
      edge,
      31,
    );
    final step = height + caption;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Padding(
          padding: EdgeInsets.symmetric(horizontal: edge),
          child: Row(
            children: [
              Expanded(
                child: _ShelfHeading(row, headingLink ? widget.seeAll : null),
              ),
              if (!headingLink && widget.seeAll != null)
                TextButton(
                  onPressed: widget.seeAll,
                  child: Text(
                    widget.seriesBook == null
                        ? context.words.libraryHomeSeeAll
                        : context.words.librarySeeSeries,
                  ),
                ),
              if (widget.upNext)
                TextButton(
                  onPressed: () => showPage<void>(
                    context,
                    Arrange(widget.session, upNext: true),
                    location: const ReaderLocation([
                      'shelf',
                      'upnext',
                    ], 'Up next'),
                  ),
                  child: Text(context.words.libraryHomeEdit),
                ),
              if (row.reason?.isNotEmpty == true)
                circle(
                  context.words.clientWhyThisRow,
                  Icons.info_outline,
                  () => showPanel<void>(context, Text(row.reason!)),
                  flat: true,
                ),
              if (arrows) ...[
                circle(
                  context.words.clientScrollLeft,
                  Icons.chevron_left,
                  () => move(-1),
                ),
                gap(10),
                circle(
                  context.words.clientScrollRight,
                  Icons.chevron_right,
                  () => move(1),
                ),
              ],
            ],
          ),
        ),
        SizedBox(
          height: two ? step * 2 + 60 : step + 46,
          child: two
              ? GridView.builder(
                  controller: scroll,
                  padding: pad,
                  scrollDirection: Axis.horizontal,
                  gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
                    crossAxisCount: 2,
                    crossAxisSpacing: 20,
                    mainAxisSpacing: 14,
                    mainAxisExtent: height * .675,
                  ),
                  itemCount: row.books.length,
                  itemBuilder: tile,
                )
              : ListView.separated(
                  padding: pad,
                  controller: scroll,
                  scrollDirection: Axis.horizontal,
                  itemCount: row.books.length,
                  separatorBuilder: (_, _) => gap(
                    d.couch
                        ? 26
                        : phone
                        ? 14
                        : 16,
                  ),
                  itemBuilder: tile,
                ),
        ),
      ],
    );
  }
}

class _ShelfHeading extends StatelessWidget {
  const _ShelfHeading(this.row, this.open);
  final BookRow row;
  final VoidCallback? open;
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final d = displayOf(context);
    final label = switch (row.builtIn) {
      'recent' =>
        d.touchTools ? w.libraryRecentlyAddedHeading : w.libraryRecentlyAdded,
      'also' =>
        d.touchTools
            ? w.libraryContinueReadingHeading
            : w.libraryContinueReading,
      'upnext' => w.libraryUpNext,
      _ => row.title,
    };
    final heading = text(
      label,
      d.couch
          ? 32
          : d.mobile && d.short
          ? 21
          : 25,
      bold: true,
      tracking: d.touchTools ? -.6 : 0,
    );
    if (open == null) return heading;
    return Align(
      alignment: AlignmentDirectional.centerStart,
      child: Press(
        '$label, ${row.builtIn == 'recent' ? w.libraryBrowseLibrary : w.libraryHomeSeeAll}',
        open!,
        ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 44),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            spacing: 4,
            children: [
              Flexible(child: heading),
              WpGlyph(
                Icons.chevron_right,
                size: 19,
                color: Tones.of(context).secondary,
              ),
            ],
          ),
        ),
        radius: 10,
        grow: false,
      ),
    );
  }
}
