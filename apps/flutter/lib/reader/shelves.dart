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
import 'cover_stage.dart';
import 'device_style.dart';
import 'home_hero.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'on_tv.dart';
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
    this.resume,
    super.key,
  });
  final LibrarySession session;
  final BookAction details, read;
  final VoidCallback library;
  final OpenStudyNote notebook;
  final AskFromBook ask;
  final FocusNode? resume;
  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: session,
    builder: (c, _) => Pending(session.home, (home) {
      final d = displayOf(context), book = home.featured;
      final rows =
          StyleScope.of(context)?.settings.homeRows ?? HomeRows.read(null);
      if (book == null && home.groups.isEmpty) {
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
          physics: const AlwaysScrollableScrollPhysics(),
          children: [
            if (d.mobile)
              Padding(
                padding: EdgeInsets.fromLTRB(
                  d.short ? d.side.clamp(20, 58) : 20,
                  10,
                  120,
                  4,
                ),
                child: Semantics(
                  header: true,
                  child: text(
                    context.words.appTabHome,
                    d.short ? 27 : 34,
                    weight: FontWeight.w700,
                    tracking: -1.3,
                    lines: 1,
                  ),
                ),
              ),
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
                passage: home.passage,
                source: home.passageChapter,
                resume: resume,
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
                    seeAll: group == 'recent' && !d.couch ? library : null,
                  ),
            if (d.couch && !session.offline)
              PluginSurface(PluginViews(session.api, PluginSlot.home)),
            gap(d.mobile ? 148 : 108),
          ],
        ),
      );
    }, retry: session.refresh),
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
    this.seeAll,
    this.seriesBook,
  });
  final bool upNext, flush;
  final VoidCallback? seeAll;
  final String? seriesBook;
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
    final height = d.shelfHeight;
    final edge = widget.flush ? 0.0 : d.discoveryEdge;
    final scale = MediaQuery.textScalerOf(context);
    final labelSize = d.couch ? 23.0 : 15.0;
    final caption = widget.seriesBook != null
        ? 0.0
        : scale.scale(labelSize) * 2.85 + 12;
    final arrows =
        d.wide &&
        !d.couch &&
        (height * .675 + 18) * row.books.length > d.w - edge * 2;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Padding(
          padding: EdgeInsets.symmetric(horizontal: edge),
          child: Row(
            children: [
              Expanded(
                child: text(
                  switch (row.builtIn) {
                    'recent' => context.words.libraryRecentlyAdded,
                    'also' => context.words.libraryContinueReading,
                    'upnext' => context.words.libraryUpNext,
                    _ => row.title,
                  },
                  d.couch
                      ? 32
                      : d.mobile
                      ? 21
                      : 25,
                  bold: true,
                ),
              ),
              if (widget.seeAll != null)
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
          height: height + 46 + caption,
          child: ListView.separated(
            padding: EdgeInsets.fromLTRB(edge, 15, edge, 31),
            controller: scroll,
            scrollDirection: Axis.horizontal,
            itemCount: row.books.length,
            separatorBuilder: (_, _) => gap(d.couch ? 26 : 16),
            itemBuilder: (c, i) {
              final book = row.books[i];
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
                        padding: const EdgeInsets.symmetric(
                          horizontal: 9,
                          vertical: 4,
                        ),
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
                      : Press(
                          book.title,
                          () => widget.open(book),
                          child,
                          radius: 10,
                        ),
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
                          BookCover(widget.session, book, height),
                          if (book.percent > 0 && row.builtIn == 'also')
                            Positioned(
                              left: 0,
                              right: 0,
                              bottom: 0,
                              child: LinearProgressIndicator(
                                value: (book.percent / 100).clamp(0.0, 1.0),
                                backgroundColor: Colors.black54,
                                color: Colors.white,
                              ),
                            ),
                        ],
                      ),
                      gap(8),
                      text(
                        book.title,
                        labelSize,
                        bold: true,
                        lines: 1,
                        tracking: -.25,
                      ),
                      if (book.author != null)
                        text(
                          book.author!,
                          labelSize - 1,
                          color: muted,
                          lines: 1,
                        ),
                    ],
                  ),
                ),
                radius: 10,
              );
            },
          ),
        ),
      ],
    );
  }
}
