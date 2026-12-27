import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/browse.dart';
import '../../data/catalog.dart';
import '../../domain/portrait_place.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/whole_words.dart';
import '../artwork.dart';
import '../collection_page.dart';
import '../cover_press.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../page_top.dart';
import '../phone_chrome.dart';
import '../shelves.dart';
import '../wide/beside.dart';
import '../wide/parts.dart';
import 'about_sheet.dart';
import 'author_desk.dart';
import 'author_hero.dart';
import 'author_shelf.dart';
import 'book_words.dart';
import 'fact_strip.dart';
import 'group_light.dart';
import 'group_parts.dart';
import 'long_shelf.dart';
import 'parts.dart';
import 'reading_button.dart';
import 'reading_length.dart';
import 'seated_cover.dart';
import 'series_order.dart';

class AuthorFace extends StatelessWidget {
  const AuthorFace(this.session, this.author, this.open, {super.key});
  final LibrarySession session;
  final CollectionDetail author;
  final BookAction open;

  @override
  Widget build(BuildContext context) => AuthorDesk(session, author, _page);

  Widget _page(BuildContext context, AuthorChanges? changes) {
    final shelf = AuthorShelf(author, readingOrder: session.readingOrder);
    final next = shelf.next((book) => readingMinutes(context, book));
    final roomy = displayOf(context).abreast;
    return AuthorPortraitWatch(
      session,
      author,
      (context, portrait) => ReachTop(
        heading: GroupTop(
          author.name,
          trailing: switch (changes) {
            final all?
                when portrait.place == PortraitPlace.none &&
                    author.biography == null =>
              AuthorChangeButton(all, inBar: true),
            _ => null,
          },
        ),
        light: (page) => GroupLight(
          session,
          switch (next?.book ?? shelf.books.firstOrNull) {
            final book? => CoverRef.of(book),
            null => null,
          },
          below: !roomy && portrait.place == PortraitPlace.across,
          child: page,
        ),
        (context, status) => ListView(
          key: PageStorageKey(('front-author', author.id)),
          clipBehavior: Clip.none,
          padding: EdgeInsets.only(
            bottom: PhoneChrome.clearanceOf(context) + 24,
          ),
          children: [
            AuthorOpening(
              session,
              author,
              portrait,
              authorStanding(context, shelf),
              status: status,
              changes: changes,
              beside: roomy ? _told(context, shelf, changes) : null,
            ),
            if (roomy)
              ..._wide(context, shelf, next)
            else
              ..._sections(context, shelf, next, portrait.place, changes),
          ],
        ),
      ),
    );
  }

  List<FactCell> _facts(BuildContext context, AuthorShelf shelf) => [
    ?livedFact(context, author),
    ?readingTimeFact(context, shelf.books),
  ];

  Widget? _about(BuildContext context, AuthorChanges? changes) =>
      switch (author.biography) {
        final life? => AboutText(
          life.text,
          name: context.words.readerAboutTitle(author.name),
          open: () =>
              unawaited(showLife(context, session, author, changes: changes)),
        ),
        null => null,
      };

  List<Widget> _told(
    BuildContext context,
    AuthorShelf shelf,
    AuthorChanges? changes,
  ) {
    final facts = _facts(context, shelf);
    return [
      if (_about(context, changes) case final about?)
        Padding(
          padding: const EdgeInsets.fromLTRB(UiEdge.page, 18, UiEdge.page, 0),
          child: about,
        ),
      if (facts.length > 1) ...[gap(22), FactStrip(facts, contained: true)],
    ];
  }

  List<Widget> _wide(
    BuildContext context,
    AuthorShelf shelf,
    AuthorNext? next,
  ) => [
    if (next != null && shelf.only != null)
      _WholeBook(session, next, open)
    else if (next != null)
      SideBySide([
        _NextBook(session, next, open, low: displayOf(context).short),
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
          child: BookWords(
            session,
            next.book,
            size: PhoneText.body,
            lines: 7,
            heading: context.words.readerAboutTitle(next.book.title),
          ),
        ),
      ], gap: 28),
    for (final (i, part) in _shelves(context, shelf, next).indexed) ...[
      if (i > 0 || next != null) gap(displayOf(context).short ? 32 : 44),
      WideRow(part, bleeds: part is! LongShelf),
    ],
  ];

  List<Widget> _shelves(
    BuildContext context,
    AuthorShelf shelf,
    AuthorNext? next,
  ) {
    final words = context.words;
    final rest = [
      for (final book in shelf.alone)
        if (book != next?.book) book,
    ];
    return [
      if (shelf.series.isNotEmpty)
        Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            FrontHeading(words.librarySeries),
            SeriesStacks(session, shelf.series, open),
          ],
        ),
      if (rest.isNotEmpty)
        LongShelf(
          session,
          shelf.series.isNotEmpty
              ? words.libraryNotInSeries
              : next == null || rest.length == 1
              ? words.libraryBooks
              : words.libraryTheOtherBooks(rest.length),
          rest,
          open,
          wide: next == null && rest.length < 3,
        ),
    ];
  }

  List<Widget> _sections(
    BuildContext context,
    AuthorShelf shelf,
    AuthorNext? next,
    PortraitPlace portrait,
    AuthorChanges? changes,
  ) {
    final facts = _facts(context, shelf);
    return [
      if (next != null)
        if (shelf.only != null && BesideList.of(context) != null)
          _WholeBook(session, next, open)
        else if (shelf.only != null && portrait != PortraitPlace.across)
          _OnlyBook(
            session,
            next.book,
            open,
            small: portrait == PortraitPlace.round,
          )
        else
          _NextBook(session, next, open, compact: author.biography != null),
      if (_about(context, changes) case final about?)
        Padding(
          padding: const EdgeInsets.fromLTRB(UiEdge.page, 24, UiEdge.page, 0),
          child: about,
        ),
      if (facts.length > 1) ...[gap(24), FactStrip(facts)],
      for (final (i, part) in _shelves(context, shelf, next).indexed) ...[
        if (i > 0 || next != null || shelf.series.isNotEmpty) gap(36),
        part,
      ],
    ];
  }
}

String authorStanding(BuildContext context, AuthorShelf shelf) {
  final words = context.words;
  final count = shelf.books.length, read = shelf.read;
  if (count == 1) return words.libraryOneOnShelf;
  if (count == 0) return bookCount(context, 0);
  return switch (read) {
    0 => words.libraryNoneFinishedYet(bookCount(context, count)),
    _ when read == count => words.libraryEveryOneFinished(count),
    _ => words.librarySomeFinished(read, read, bookCount(context, count)),
  };
}

String nextReason(ReaderStrings words, AuthorNext next) => switch (next.why) {
  NextWhy.reading => words.libraryAuthorReadingNow,
  NextWhy.continues => words.libraryNextInSeries(next.series),
  NextWhy.begins => words.libraryFirstInSeries(next.series),
  NextWhy.shortest => words.libraryShortestUnread,
  NextWhy.only => words.libraryOnShelfNow,
};

class _NextBook extends StatelessWidget {
  const _NextBook(
    this.session,
    this.next,
    this.open, {
    this.compact = false,
    this.low = false,
  });
  final LibrarySession session;
  final AuthorNext next;
  final BookAction open;
  final bool compact, low;

  @override
  Widget build(BuildContext context) {
    final book = next.book;
    final tall = low ? giantText(context) : largeText(context);
    final height = tall
        ? 140.0
        : compact
        ? 138.0
        : low
        ? 150.0
        : 204.0;
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
      child: Flex(
        direction: tall ? Axis.vertical : Axis.horizontal,
        crossAxisAlignment: tall
            ? CrossAxisAlignment.start
            : CrossAxisAlignment.end,
        mainAxisSize: MainAxisSize.min,
        spacing: tall ? 12 : 18,
        children: [
          if (!giantText(context) && !(tall && compact))
            CoverButton(session, book, height, open),
          Flexible(child: _words(context, book, tall)),
        ],
      ),
    );
  }

  Widget _words(BuildContext context, CatalogBook book, bool tall) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      text(
        nextReason(context.words, next),
        PhoneText.second.size,
        color: quietOnTint(context),
        tracking: -.2,
      ),
      gap(4),
      LayoutBuilder(
        builder: (context, box) => WholeWords(
          book.title,
          heading: true,
          (compact ? PhoneText.lead : PhoneText.heading).size,
          room: box.maxWidth,
          weight: FontWeight.w700,
          tracking: -.5,
          height: 1.12,
          lines: compact && !tall ? 2 : 4,
        ),
      ),
      gap(6),
      if (placeStanding(context, book) case final line?)
        text(
          line,
          PhoneText.second.size,
          color: quietOnTint(context),
          tracking: -.2,
        ),
      if (book.status == 'reading')
        if (book.share case final share?) ...[
          gap(compact ? 7 : 10),
          PlaceLine(share),
        ],
      gap(compact ? 11 : 14),
      LayoutBuilder(
        builder: (context, box) =>
            ReadingButton(session, book, open, height: 44, room: box.maxWidth),
      ),
    ],
  );
}

class CoverButton extends StatelessWidget {
  const CoverButton(
    this.session,
    this.book,
    this.height,
    this.open, {
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final double height;
  final BookAction open;

  static const _large = 200.0;

  @override
  Widget build(BuildContext context) => CoverPress(
    session,
    book,
    book.title,
    () => open(book),
    linkedCover(
      context,
      book.id,
      SeatedCover(
        session,
        CoverRef.of(book),
        height,
        framed: true,
        marked: height < _large,
      ),
    ),
    radius: UiCorner.small,
  );
}

class _WholeBook extends StatelessWidget {
  const _WholeBook(this.session, this.next, this.open);
  final LibrarySession session;
  final AuthorNext next;
  final BookAction open;

  static const _shape = 2 / 3;

  @override
  Widget build(BuildContext context) {
    final book = next.book;
    final width = MediaQuery.sizeOf(context).width;
    final large = giantText(context);
    final height = displayOf(context).short
        ? 190.0
        : (width * .42 / _shape).clamp(230.0, 400.0);
    final room = width - (large ? 0 : height * _shape + 30) - 48;
    return WideRow(
      Padding(
        padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
        child: Flex(
          direction: large ? Axis.vertical : Axis.horizontal,
          crossAxisAlignment: CrossAxisAlignment.start,
          mainAxisSize: MainAxisSize.min,
          spacing: large ? 18 : 30,
          children: [
            CoverButton(session, book, height, open),
            Flexible(
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 520),
                child: _words(context, book, room),
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _words(BuildContext context, CatalogBook book, double room) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    mainAxisSize: MainAxisSize.min,
    children: [
      WholeWords(
        book.title,
        heading: true,
        PhoneText.title.size,
        room: room,
        weight: FontWeight.w700,
        tracking: -.85,
        height: 1.09,
        lines: 4,
      ),
      if (placeStanding(context, book) case final line?) ...[
        gap(8),
        text(
          line,
          PhoneText.body.size,
          color: quietOnTint(context),
          tracking: -.3,
        ),
      ],
      if (book.status == 'reading')
        if (book.share case final share?) ...[
          gap(10),
          SizedBox(width: 200, child: PlaceLine(share)),
        ],
      gap(18),
      ReadingButton(session, book, open, height: 44, room: room),
      gap(24),
      BookWords(session, book, size: PhoneText.body, lines: 9),
    ],
  );
}

class _OnlyBook extends StatelessWidget {
  const _OnlyBook(this.session, this.book, this.open, {this.small = false});
  final LibrarySession session;
  final CatalogBook book;
  final BookAction open;
  final bool small;

  @override
  Widget build(BuildContext context) => Column(
    children: [
      gap(6),
      CoverButton(
        session,
        book,
        giantText(context)
            ? 190
            : small
            ? 236
            : 336,
        open,
      ),
      gap(22),
      Padding(
        padding: const EdgeInsets.symmetric(horizontal: 32),
        child: WholeWords(
          book.title,
          heading: true,
          PhoneText.title.size,
          room: pageRoom(context, 24),
          weight: FontWeight.w700,
          tracking: -.85,
          height: 1.09,
          align: TextAlign.center,
        ),
      ),
      if (placeStanding(context, book) case final line?) ...[
        gap(5),
        text(
          line,
          PhoneText.body.size,
          color: quietOnTint(context),
          tracking: -.3,
        ),
      ],
      gap(18),
      ReadingButton(
        session,
        book,
        open,
        width: giantText(context) ? null : 226,
      ),
    ],
  );
}

class SeriesStacks extends StatelessWidget {
  const SeriesStacks(this.session, this.all, this.open, {super.key});
  final LibrarySession session;
  final List<AuthorSeries> all;
  final BookAction open;

  @override
  Widget build(BuildContext context) => SingleChildScrollView(
    scrollDirection: Axis.horizontal,
    clipBehavior: Clip.none,
    padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
    child: Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 26,
      children: [for (final series in all) _stack(context, series)],
    ),
  );

  Widget _stack(BuildContext context, AuthorSeries series) {
    final wide = giantText(context) ? 300.0 : 150.0;
    final order = series.order;
    final standing = order.begun
        ? context.words.libraryFinishedOf(order.read, order.books.length)
        : bookCount(context, order.books.length);
    return Press(
      '${series.name}, $standing',
      () => unawaited(
        showGroup(context, session, open, GroupType.series, series.id),
      ),
      SizedBox(
        width: wide,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            CoverPile(
              session,
              [for (final book in order.front.take(3)) CoverRef.of(book)],
              168,
              step: 14,
            ),
            gap(12),
            WholeWords(
              series.name,
              PhoneText.body.size,
              room: wide,
              weight: FontWeight.w600,
              lines: largeText(context) ? 4 : 2,
              tracking: -.35,
            ),
            gap(2),
            text(
              standing,
              PhoneText.second.size,
              color: quiet(context),
              tracking: -.2,
            ),
            gap(8),
            OrderLine(orderLine(order), height: 4),
          ],
        ),
      ),
      radius: UiCorner.small,
    );
  }
}

List<(VolumeState, int)> orderLine(SeriesOrder order) => [
  for (final volume in order.numbered ? order.ordered : order.volumes)
    switch (volume.book) {
      null => (VolumeState.missing, 0),
      final book when volume.finished => (VolumeState.finished, book.percent),
      final book when volume.reading => (VolumeState.reading, book.share ?? 0),
      _ => (VolumeState.unread, 0),
    },
];
