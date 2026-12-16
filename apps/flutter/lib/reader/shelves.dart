import 'home_hero.dart';
import 'i18n/language.dart';
import 'catch_up.dart';
import 'plugins/views.dart';
import '../domain/home_rows.dart';
import 'collections/shelf_index.dart';
import 'collections/arrange.dart';
import 'device_style.dart';
import 'on_tv.dart';
import '../data/reading_settings.dart';
import 'dart:math' as math;
import 'package:flutter/material.dart';
import '../data/catalog.dart';
import '../data/api.dart';
import '../data/discovery.dart';
import '../kit.dart';
import 'artwork.dart';
import 'components.dart';
import 'library_session.dart';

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
      return BookLight(
        session,
        book,
        RefreshIndicator(
          onRefresh: () async {
            session.refresh();
            try {
              await session.home;
            } on ApiFailure {
              /* Pending renders the connection error. */
            }
          },
          child: ListView(
            key: const PageStorageKey('discovery'),
            physics: const AlwaysScrollableScrollPhysics(),
            children: [
              if (home.offline)
                ListTile(
                  leading: Icon(Icons.cloud_off_outlined),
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
              gap(34),
            ],
          ),
        ),
      );
    }, retry: session.refresh),
  );
}

class BookHero extends StatelessWidget {
  const BookHero(
    this.session,
    this.book,
    this.more,
    this.read, {
    super.key,
    this.passage,
    this.resume,
  });
  final LibrarySession session;
  final CatalogBook book;
  final VoidCallback? more, read;
  final String? passage;
  final FocusNode? resume;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final size = d.couch
        ? 356.0
        : d.short
        ? 145.0
        : d.mobile
        ? math.min(262.0, d.h * .29)
        : math.min(325.0, d.h * .34);
    final minutes = StyleScope.pace(
      context,
    ).minutes(book.wordsLeft, book.minutesLeft);
    final meta = [
      if (book.author?.isNotEmpty == true) book.author!,
      if (book.chapter != null) 'Chapter ${book.chapter}',
      if (book.percent > 0) '${book.percent}%',
      if (minutes != null) '$minutes min left',
    ].join('  ·  ');
    final cover = BookCover(session, book, size, lifted: true);
    final art = more == null
        ? cover
        : Press(book.title, more!, cover, radius: 12);
    final description = Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        text(
          book.title,
          d.couch
              ? 52
              : d.mobile
              ? 30
              : 41,
          book: true,
          lines: 2,
          height: 1.1,
          align: TextAlign.center,
        ),
        if (meta.isNotEmpty) ...[
          gap(8),
          text(
            meta,
            d.couch ? 23 : 16,
            color: muted,
            lines: 2,
            align: TextAlign.center,
          ),
        ],
        if (passage != null && !d.mobile && d.h >= 760) ...[
          gap(12),
          text(
            '“$passage”',
            d.couch ? 24 : 19,
            book: true,
            lines: 2,
            color: muted,
            align: TextAlign.center,
          ),
        ],
        gap(d.couch ? 24 : 18),
        Wrap(
          alignment: WrapAlignment.center,
          spacing: 12,
          runSpacing: 10,
          children: [
            if (read != null)
              Semantics(
                container: true,
                child: FutureBuilder<ReadingWay>(
                  future: session.openingWay(book.id),
                  builder: (c, state) {
                    final started = book.percent > 0 || book.chapter != null;
                    final (label, icon) = switch (state.data ??
                        ReadingWay.page) {
                      ReadingWay.focus => (
                        started ? 'Resume Focus' : 'Start Focus',
                        Icons.center_focus_strong,
                      ),
                      ReadingWay.listen => (
                        started ? 'Continue listening' : 'Start listening',
                        Icons.headphones,
                      ),
                      ReadingWay.page => (
                        started ? 'Resume reading' : 'Read',
                        Icons.menu_book_rounded,
                      ),
                    };
                    return action(
                      label,
                      icon,
                      read!,
                      primary: true,
                      first: d.couch,
                      focusNode: resume,
                      tv: d.couch,
                    );
                  },
                ),
              ),
            if (more != null)
              circle(
                context.words.clientBookDetails,
                Icons.info_outline,
                more!,
                size: d.couch ? 66 : 46,
              ),
          ],
        ),
      ],
    );
    return Padding(
      padding: EdgeInsets.fromLTRB(
        d.inset,
        d.couch ? 38 : 18,
        d.inset,
        d.couch ? 48 : 34,
      ),
      child: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 870),
          child: d.short
              ? Row(
                  mainAxisAlignment: MainAxisAlignment.center,
                  children: [
                    art,
                    gap(30),
                    Flexible(child: description),
                  ],
                )
              : Column(children: [art, gap(d.couch ? 30 : 21), description]),
        ),
      ),
    );
  }
}

class BookShelf extends StatefulWidget {
  const BookShelf(
    this.session,
    this.row,
    this.open, {
    super.key,
    this.upNext = false,
    this.seeAll,
  });
  final bool upNext;
  final VoidCallback? seeAll;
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
    final height = d.couch
        ? 290.0
        : d.mobile
        ? 186.0
        : 232.0;
    final arrows =
        d.wide &&
        !d.couch &&
        (height * .675 + 18) * row.books.length > d.w - d.inset * 2;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Padding(
          padding: EdgeInsets.symmetric(horizontal: d.inset),
          child: Row(
            children: [
              Expanded(
                child: text(
                  switch (row.builtIn) {
                    'recent' => context.words.libraryRecentlyAdded,
                    'also' => context.words.libraryHomeAlsoReading,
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
                  child: Text(context.words.libraryHomeSeeAll),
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
          height: height + 46,
          child: ListView.separated(
            padding: EdgeInsets.fromLTRB(d.inset, 15, d.inset, 31),
            controller: scroll,
            scrollDirection: Axis.horizontal,
            itemCount: row.books.length,
            separatorBuilder: (_, _) => gap(d.couch ? 26 : 16),
            itemBuilder: (c, i) {
              final book = row.books[i];
              return Press(
                book.title,
                () => widget.open(book),
                BookCover(widget.session, book, height),
                radius: 10,
              );
            },
          ),
        ),
      ],
    );
  }
}
