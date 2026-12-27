import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../data/reading_settings.dart' show ReadingWay;
import '../../../domain/book_outline.dart';
import '../../../domain/reading_pace.dart';
import '../../../ui/couch/standing.dart';
import '../../../ui/symbol_view.dart';
import '../../chapter_name.dart';
import '../../contents/names.dart';
import '../../corners/icons.dart';
import '../../front/couch/here_time.dart';
import '../../front/couch/reading_lane.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../reading_session.dart';
import '../../tv_controls.dart';
import '../desk.dart';
import 'cards.dart';
import 'desk.dart';
import 'info.dart';
import 'people.dart';
import 'source.dart';
import 'speed.dart';

enum BookPanel { info, chapter, chapters, reading, more }

class BookPanels {
  const BookPanels(
    this.context,
    this.session,
    this.book,
    this.tv,
    this.acts,
    this.desk,
    this.source,
  );
  final BuildContext context;
  final LibrarySession session;
  final CatalogBook book;
  final TvControls tv;
  final TvActs acts;
  final PauseDesk desk;
  final PauseSource source;

  ReadingSession get r => source.r;
  ReaderStrings get words => context.words;

  List<PauseButton> get buttons {
    final listens = tv.way == ReadingWay.listen;
    final speed = tv.able.speed ? tv.speed : null;
    return [
      (
        name: listens ? words.tvPauseFocusHere : words.tvPauseListenHere,
        value: null,
        icon: null,
        symbol: (listens ? ReadingWay.focus : ReadingWay.listen).mark,
        run: (_) => tv.swap(goesOn: true),
      ),
      if (speed != null)
        (
          name: words.settingsSpeed,
          value: speedSaid(words, speed),
          icon: Icons.speed,
          symbol: null,
          run: (button) => unawaited(showTvSpeeds(button, tv)),
        ),
      if (acts.music case final run?)
        (
          name: words.tvPauseMusic,
          value: null,
          icon: CornerIcons.music,
          symbol: null,
          run: (_) => run(),
        ),
    ];
  }

  List<PausePanel> all(List<PersonMet> people, List<CatalogBook> reading) => [
    _info(),
    if (people.isNotEmpty) _people(people),
    ?_chapters(),
    if (reading.isNotEmpty && acts.read != null) _reading(reading),
    _more(),
  ];

  PauseCard _tool(
    String name,
    VoidCallback run, {
    IconData? icon,
    WpSymbol? symbol,
  }) => (
    name: name,
    run: run,
    face: (_, lit) => PauseToolCard(name, icon: icon, symbol: symbol, lit: lit),
  );

  Future<void> _go(int section, int offset) async {
    await tv.goTo(r.edition.chapters[section], offset);
    tv.play();
  }

  PausePanel _info() {
    final (:section, first: offset, count: _, size: _) =
        source.span.parts.first;
    return PausePanel(
      BookPanel.info,
      words.tvPauseInfo,
      width: PauseToolCard.width,
      beside: PauseInfo(session, book, r),
      cards: [
        _tool(
          words.tvPauseFromStart,
          () => unawaited(_go(section, offset)),
          icon: Icons.replay,
        ),
        if (acts.about case final run?)
          _tool(words.tvPauseBookPage, run, icon: CornerIcons.about),
      ],
    );
  }

  PausePanel _people(List<PersonMet> people) => PausePanel(
    BookPanel.chapter,
    words.tvPauseInChapter,
    width: PausePersonCard.width,
    cards: [
      for (final one in people)
        (
          name: [
            one.name,
            if (!one.here) words.tvPauseEarlier,
            one.quote,
          ].join('. '),
          run: () {
            if (!one.here) return;
            final section = r.edition.chapters.indexOf(one.href);
            if (source.stepAt(section, one.start) case final step?) {
              desk.look(step);
            }
          },
          face: (_, lit) => PausePersonCard((
            name: one.name,
            quote: one.quote,
            earlier: one.here ? null : words.tvPauseEarlier,
          ), lit: lit),
        ),
    ],
  );

  PausePanel? _chapters() {
    final names = BookNames(r, words), rows = names.outline;
    if (rows.length < 2) return null;
    final here = math.max(0, outlineAt(rows, r.section, r.offset));
    final pace = tv.way == ReadingWay.listen
        ? ReadingPace.aloud(tv.voice?.rate ?? 1)
        : ReadingPace(r.wpm);
    final printed = r.printed, shared = <int>{}, seen = <int>{};
    for (final row in rows) {
      if (!seen.add(row.section)) shared.add(row.section);
    }
    PauseChapter chapter(int i) {
      final row = rows[i], facts = names.facts(row.section);
      final one = printed?.at(row.section, row.offset);
      final minutes = one != null
          ? pace.minutes(printed!.between(one.from, one.to).words, null)
          : shared.contains(row.section)
          ? null
          : pace.section(facts);
      final number = shared.contains(row.section)
          ? numberSaidBy(row)
          : row.offset > 0
          ? null
          : saidNumber(facts?['chapter'] as int?, row.title);
      final name = namedChapter(words, null, row.title);
      return (
        number: number,
        name: number == null || name == null
            ? name
            : onlyItsNumber(name, number)
            ? null
            : withoutItsNumber(name, number),
        time: minutes == null ? null : shortTime(words, minutes),
        here: i == here,
        read: i < here || facts?['completed'] == true && i != here,
      );
    }

    return PausePanel(
      BookPanel.chapters,
      words.libraryBookChapters,
      width: PauseChapterCard.width,
      first: here,
      cards: [
        for (final (i, row) in rows.indexed)
          (
            name: [
              row.title,
              if (i == here) words.couchChapterNow,
              if (i < here) words.couchChapterRead,
            ].join(', '),
            run: () =>
                i == here ? tv.play() : unawaited(_go(row.section, row.offset)),
            face: (_, lit) => PauseChapterCard(chapter(i), lit: lit),
          ),
      ],
    );
  }

  PausePanel _reading(List<CatalogBook> books) => PausePanel(
    BookPanel.reading,
    words.couchContinueReading,
    width: ReadingLane.widthIn(context),
    cards: [
      for (final one in books)
        (
          name: [one.title, ?one.author].join(', '),
          run: () => acts.read!(one),
          face: (_, lit) => Standing(lit, child: ReadingCard(session, one)),
        ),
    ],
  );

  PausePanel _more() => PausePanel(
    BookPanel.more,
    words.readerMore,
    width: PauseToolCard.width,
    cards: [
      _tool(
        words.tvPauseReadPage,
        () => tv.setMode(ReadingWay.page),
        symbol: WpSymbol.viewPage,
      ),
      _tool(words.readerContents, acts.contents, icon: CornerIcons.contents),
      _tool(
        tv.bookmarked ? words.readerRemoveBookmark : words.clientAddBookmark,
        acts.bookmark,
        symbol: tv.bookmarked ? WpSymbol.bookmarkFilled : WpSymbol.bookmark,
      ),
      if (acts.ask case final run?)
        _tool(words.readerAsk, run, icon: CornerIcons.ask),
      if (acts.xray case final run?)
        _tool(words.settingsXray, run, icon: CornerIcons.xray),
      _tool(words.readerThemesSettings, acts.themes, icon: CornerIcons.themes),
      _tool(words.tvPauseRest, acts.more, icon: CornerIcons.more),
    ],
  );
}
