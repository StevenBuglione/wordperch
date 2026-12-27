import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/discovery.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/clear_top.dart';
import '../../ui/riding_title.dart';
import '../../ui/spoken_turn.dart';
import '../../ui/whole_words.dart';
import '../../ui/wp_glyph.dart';
import '../again.dart';
import '../artwork.dart';
import '../book_material.dart';
import '../book_overview.dart';
import '../components.dart';
import '../front/fact_strip.dart';
import '../front/home_opening.dart';
import '../front/parts.dart';
import '../front/reading_length.dart';
import '../gone_book.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../listening/recorded_line.dart';
import '../loan_actions.dart';
import '../phone_book_actions.dart';
import '../shelves.dart' show BookShelf;
import '../watch/phone_rows.dart';
import 'arrows.dart';
import 'book_facts.dart';
import 'book_series.dart';
import 'opening.dart';
import 'parts.dart';
import 'room.dart';

class WideBookPage extends StatelessWidget {
  const WideBookPage(
    this.session,
    this.detail, {
    required this.scroll,
    required this.above,
    required this.below,
    required this.chapters,
    required this.beside,
    required this.read,
    required this.listen,
    required this.notes,
    required this.whole,
    required this.showWhole,
    this.status = 0,
    this.writer,
    this.jacketKey,
    super.key,
  });
  final LibrarySession session;
  final Details detail;
  final ScrollController scroll;
  final double status, above, below;
  final Widget Function(Details detail) chapters;
  final List<Widget> Function(Details detail) beside;
  final ValueChanged<CatalogBook> read, listen;
  final ValueChanged<String>? writer;
  final VoidCallback showWhole, notes;
  final bool whole;
  final Key? jacketKey;

  static const apart = 36.0;
  static const _columns = 760.0, _factsFrom = 1080.0;

  static double _before(List<Widget> parts, int i) =>
      i > 0 && parts[i - 1] is PhoneFilmsOfBook ? 0 : apart;

  static bool _told(BuildContext context) =>
      MediaQuery.sizeOf(context).width >= _factsFrom &&
      !displayOf(context).short;

  @override
  Widget build(BuildContext context) {
    final width = MediaQuery.sizeOf(context).width;
    final side = WideRoom.sideOf(context) - UiEdge.page;
    final short = displayOf(context).short;
    final more = beside(detail);
    return LayoutBuilder(
      builder: (context, box) => OverflowBox(
        alignment: Alignment.bottomCenter,
        minHeight: box.maxHeight + status,
        maxHeight: box.maxHeight + status,
        child: ClearTop(
          clock: status,
          child: ArrowReach(
            CustomScrollView(
              controller: scroll,
              slivers: [
                SliverToBoxAdapter(child: SizedBox(height: status + above)),
                SliverToBoxAdapter(child: _opening(context)),
                SliverToBoxAdapter(child: SizedBox(height: short ? 22 : 40)),
                if (short) ...[
                  SliverToBoxAdapter(child: _synopsis()),
                  const SliverToBoxAdapter(child: SizedBox(height: 22)),
                ],
                if (short || width < _columns) ...[
                  SliverPadding(
                    padding: EdgeInsets.symmetric(horizontal: side),
                    sliver: chapters(detail),
                  ),
                  for (final (i, part) in more.indexed)
                    SliverPadding(
                      padding: EdgeInsets.only(top: _before(more, i)),
                      sliver: SliverToBoxAdapter(
                        child: WideRow(part, bleeds: part is BookShelf),
                      ),
                    ),
                ] else
                  SliverPadding(
                    padding: EdgeInsetsDirectional.only(start: side),
                    sliver: SliverCrossAxisGroup(
                      slivers: [
                        SliverCrossAxisExpanded(
                          flex: 11,
                          sliver: FocusTraversalGroup(child: chapters(detail)),
                        ),
                        SliverConstrainedCrossAxis(
                          maxExtent: width < WideRoom.columns ? 8 : 28,
                          sliver: const SliverToBoxAdapter(
                            child: SizedBox.shrink(),
                          ),
                        ),
                        SliverCrossAxisExpanded(
                          flex: 8,
                          sliver: SliverToBoxAdapter(
                            child: FactsAbove(
                              shown: _told(context),
                              child: FocusTraversalGroup(
                                child: Padding(
                                  padding: const EdgeInsets.only(top: 9),
                                  child: Column(
                                    crossAxisAlignment:
                                        CrossAxisAlignment.stretch,
                                    children: [
                                      for (final (i, part) in more.indexed)
                                        Padding(
                                          padding: EdgeInsetsDirectional.only(
                                            top: i == 0 ? 0 : _before(more, i),
                                            end: side,
                                          ),
                                          child: Measured(
                                            part is BookShelf
                                                ? BookSeries.of(
                                                    part,
                                                    detail.book,
                                                  )
                                                : part,
                                          ),
                                        ),
                                    ],
                                  ),
                                ),
                              ),
                            ),
                          ),
                        ),
                      ],
                    ),
                  ),
                SliverToBoxAdapter(child: SizedBox(height: below)),
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget _synopsis() =>
      BookSynopsis(detail, whole: whole, showWhole: showWhole);

  Widget _opening(BuildContext context) {
    final side = WideRoom.sideOf(context);
    final height = WideOpening.coverHeight(context) * .96;
    final large = WideOpening.large(context);
    final short = displayOf(context).short;
    final known = detail.book;
    final author = known.author ?? detail.writers.firstOrNull;
    final saved = session.readingSpot.value;
    final heard = known.recording;
    final told = _told(context);
    final length = readingLength(context, known);
    final said = known.over
        ? finishedOn(context, known.finishedAt)
        : known.recorded && known.percent <= 0
        ? ''
        : [
            for (final part in HomeOpening.standing(
              context,
              known,
              saved?.book.id == known.id ? saved : null,
            ))
              if (part != author && !(told && part == length)) part,
            if (detail.count case final count?
                when !told && !short && detail.starting)
              context.words.libraryChapterCount(count, count),
          ].join('  ·  ');
    final facts = _told(context)
        ? bookFacts(context, detail)
        : const <FactCell>[];
    return Padding(
      padding: EdgeInsets.symmetric(horizontal: side),
      child: Row(
        spacing: WideOpening.gapBeside(context),
        children: [
          linkedJacket(
            context,
            BookCover(
              session,
              known,
              height,
              lifted: true,
              cut: CoverCut.whole,
              marked: false,
            ),
            key: jacketKey,
          ),
          Expanded(
            child: SpokenTurn(
              1,
              child: Align(
                alignment: AlignmentDirectional.centerStart,
                child: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 640),
                  child: LayoutBuilder(
                    builder: (context, box) => Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Semantics(
                          header: true,
                          child: LargeTitle(
                            WholeWords(
                              known.title,
                              WideOpening.name(context),
                              room: box.maxWidth,
                              weight: FontWeight.w700,
                              tracking: large ? -1.6 : -1.25,
                              height: 1.06,
                              lines: 3,
                            ),
                          ),
                        ),
                        gap(6),
                        if (author != null) _author(context, author),
                        if (said.isNotEmpty)
                          text(
                            said,
                            PhoneText.body.size,
                            tracking: -.35,
                            color: Tones.of(context).coverCaption,
                          ),
                        if (heard case final copy?)
                          RecordedLine(known, copy, details: detail.recording),
                        if (known.loan case final loan?)
                          text(
                            borrowedUntil(context, loan),
                            PhoneText.body.size,
                            tracking: -.35,
                            color: Tones.of(context).coverCaption,
                          ),
                        if (!short) ...[
                          gap(20),
                          Transform.translate(
                            offset: const Offset(-UiEdge.page, 0),
                            child: _synopsis(),
                          ),
                        ],
                        gap(16),
                        if (detail.unavailable)
                          GoneBook(detail, notes, centred: false)
                        else if (detail.opens)
                          PhoneBookActions(
                            session,
                            known,
                            read: () => read(known),
                            listen: () => listen(known),
                          ),
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ),
          if (facts.isNotEmpty)
            SpokenTurn(
              2,
              child: SizedBox(width: 214, child: FactColumn(facts)),
            ),
        ],
      ),
    );
  }

  Widget _author(BuildContext context, String author) {
    final line = Row(
      mainAxisSize: MainAxisSize.min,
      spacing: 4,
      children: [
        Flexible(
          child: text(author, PhoneText.lead.size, tracking: -.4, lines: 1),
        ),
        if (writer != null)
          WpGlyph(Icons.chevron_right, size: 17, color: quiet(context)),
      ],
    );
    return switch (writer) {
      final open? => Press(
        context.words.libraryBookBy(author),
        () => open(author),
        ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 40),
          child: Align(
            alignment: AlignmentDirectional.centerStart,
            widthFactor: 1,
            child: line,
          ),
        ),
        radius: UiCorner.small,
        grow: false,
      ),
      null => line,
    };
  }
}

class WideBookWaiting extends StatelessWidget {
  const WideBookWaiting(
    this.session,
    this.book, {
    required this.above,
    this.jacketKey,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final double above;
  final Key? jacketKey;

  @override
  Widget build(BuildContext context) => SingleChildScrollView(
    physics: const NeverScrollableScrollPhysics(),
    padding: EdgeInsets.fromLTRB(
      WideRoom.sideOf(context),
      above,
      WideRoom.sideOf(context),
      0,
    ),
    child: Row(
      spacing: WideOpening.gapBeside(context),
      children: [
        linkedJacket(
          context,
          BookCover(
            session,
            book,
            WideOpening.coverHeight(context) * .96,
            lifted: true,
            cut: CoverCut.whole,
            marked: false,
          ),
          key: jacketKey,
        ),
        const Expanded(
          child: Center(child: CircularProgressIndicator.adaptive()),
        ),
      ],
    ),
  );
}
