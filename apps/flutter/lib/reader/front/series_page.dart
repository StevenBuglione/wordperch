import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../data/browse.dart';
import '../../data/catalog.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/riding_title.dart';
import '../../ui/whole_words.dart';
import '../../ui/wp_glyph.dart';
import '../collection_page.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../page_top.dart';
import '../phone_chrome.dart';
import '../shelves.dart';
import '../wide/opening.dart';
import '../wide/parts.dart';
import '../wide/room.dart';
import 'about_sheet.dart';
import 'fact_strip.dart';
import 'group_light.dart';
import 'group_parts.dart';
import 'parts.dart';
import 'reading_button.dart';
import 'reading_steps.dart';
import 'seated_cover.dart';
import 'series_order.dart';

class SeriesFace extends StatelessWidget {
  const SeriesFace(this.session, this.series, this.open, {super.key});
  final LibrarySession session;
  final CollectionDetail series;
  final BookAction open;

  @override
  Widget build(BuildContext context) {
    final order = SeriesOrder.of(series);
    final facts = seriesFacts(context, series, order);
    final roomy = displayOf(context).roomy;
    return ReachTop(
      heading: GroupTop(series.name),
      (context, status) => GroupLight(
        session,
        order.front.firstOrNull,
        child: ListView(
          key: PageStorageKey(('front-series', series.id)),
          clipBehavior: Clip.none,
          padding: EdgeInsets.only(
            top: roomy ? status + 22 : status - 36,
            bottom: PhoneChrome.clearanceOf(context) + 24,
          ),
          children: roomy
              ? _wide(context, order, facts)
              : [
                  if (order.books.isNotEmpty) ...[
                    CoverFan(session, order.front, 178),
                    gap(18),
                  ] else
                    gap(44),
                  _Opening(session, series, order, open),
                  if (_about(context, order) case final about?) ...[
                    gap(22),
                    about,
                  ],
                  if (facts.length > 1) ...[gap(22), FactStrip(facts)],
                  gap(26),
                  _steps(order),
                ],
        ),
      ),
    );
  }

  Widget _steps(SeriesOrder order) => ReadingSteps(
    session,
    order,
    open,
    nextSummary: series.nextSummary == series.summary
        ? null
        : series.nextSummary,
  );

  List<Widget> _wide(
    BuildContext context,
    SeriesOrder order,
    List<FactCell> facts,
  ) {
    final page = MediaQuery.sizeOf(context);
    final about = _about(context, order);
    final told = [
      if (about != null) ...[
        about,
        if (facts.length > 1) ...[gap(28), FactStrip(facts)],
      ],
    ];
    final opening = _Opening(
      session,
      series,
      order,
      open,
      large: WideOpening.name(context),
    );
    final side = Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: told,
    );
    final beside = page.width >= WideRoom.columns;
    return [
      FrontBeside(
        CoverFan.fitting(
          session,
          order.front,
          tall: WideOpening.coverHeight(page) * .8,
          wide: (page.width - 2 * WideRoom.side(page.width)) * .45,
        ),
        about != null || facts.length < 2
            ? opening
            : Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [opening, gap(26), FactStrip(facts)],
              ),
      ),
      gap(44),
      if (told.isEmpty)
        SideBySide([_steps(order)])
      else if (beside)
        SideBySide([_steps(order), side], shares: const [11, 8], gap: 28)
      else ...[
        WideRow(side),
        gap(30),
        WideRow(_steps(order)),
      ],
    ];
  }

  Widget? _about(BuildContext context, SeriesOrder order) {
    final summary = series.summary?.trim() ?? '';
    if (summary.isEmpty) return null;
    if (series.summaryBook case final id? when !order.reached(id)) return null;
    final words = context.words;
    final told = order.volumes
        .where((v) => v.book != null && v.book!.id == series.summaryBook)
        .firstOrNull;
    final subject = switch (told) {
      null => series.name,
      SeriesVolume(:final spoken?) => words.libraryVolume(spoken),
      SeriesVolume(:final book) => book!.title,
    };
    final name = words.readerAboutTitle(subject);
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
      child: AboutText(
        summary,
        heading: told == null ? null : name,
        name: name,
        open: () => unawaited(
          showBlurb(
            context,
            told?.book?.title ?? series.name,
            summary,
            session: session,
            book: told?.book,
          ),
        ),
      ),
    );
  }
}

class CoverFan extends StatelessWidget {
  const CoverFan(this.session, this.books, this.height, {super.key});
  final LibrarySession session;
  final List<CatalogBook> books;
  final double height;

  static const _places = [
    (0.0, 1.0),
    (.44, .84),
    (-.44, .84),
    (.74, .68),
    (-.74, .68),
  ];

  static Widget? fitting(
    LibrarySession session,
    List<CatalogBook> books, {
    required double tall,
    required double wide,
  }) {
    if (books.isEmpty) return null;
    final across = switch (books.length) {
      1 => .7,
      2 => 1.24,
      3 => 1.46,
      _ => 1.94,
    };
    final height = math.min(tall, wide / across);
    return SizedBox(
      width: height * across,
      child: CoverFan(session, books, height),
    );
  }

  @override
  Widget build(BuildContext context) {
    final shown = books.take(_places.length).toList();
    final lean = shown.length == 2 ? height * .2 : 0.0;
    return SizedBox(
      height: height,
      child: Stack(
        alignment: Alignment.bottomCenter,
        clipBehavior: Clip.none,
        children: [
          for (final (i, book) in shown.indexed.toList().reversed)
            Transform.translate(
              key: ValueKey(book.id),
              offset: Offset(_places[i].$1 * height - lean, 0),
              child: SeatedCover(
                session,
                CoverRef.of(book),
                height * _places[i].$2,
              ),
            ),
        ],
      ),
    );
  }
}

class _Opening extends StatelessWidget {
  const _Opening(
    this.session,
    this.series,
    this.order,
    this.open, {
    this.large,
  });
  final LibrarySession session;
  final CollectionDetail series;
  final SeriesOrder order;
  final BookAction open;
  final double? large;

  bool get beside => large != null;
  TextAlign get _align => beside ? TextAlign.start : TextAlign.center;

  String? _label(BuildContext context, SeriesVolume next) {
    final words = context.words;
    final number = next.spoken;
    if (next.reading) {
      return number == null
          ? words.libraryBookResume
          : words.libraryVolumeResume(number);
    }
    if (!order.numbered) return null;
    if (number == null) return words.libraryReadTitle(next.book!.title);
    return order.begun
        ? words.libraryVolumeContinue(number)
        : words.libraryVolumeStart(number);
  }

  @override
  Widget build(BuildContext context) => Padding(
    padding: EdgeInsets.symmetric(horizontal: beside ? UiEdge.page : 32),
    child: Column(
      crossAxisAlignment: beside
          ? CrossAxisAlignment.start
          : CrossAxisAlignment.center,
      children: [
        LargeTitle(
          Semantics(
            header: true,
            child: WholeWords(
              series.name,
              large ?? PhoneText.title.size,
              room: pageRoom(context, beside ? 0 : 24),
              weight: FontWeight.w700,
              tracking: beside ? -1.4 : -.85,
              height: 1.09,
              align: _align,
            ),
          ),
        ),
        if (series.author case final author? when author.isNotEmpty)
          _Author(author, beside: beside, switch (series.authorId) {
            final id? => () => unawaited(
              showGroup(context, session, open, GroupType.author, id),
            ),
            null => null,
          }),
        gap(8),
        ..._doing(context),
      ],
    ),
  );

  List<Widget> _doing(BuildContext context) {
    final words = context.words;
    final next = order.next;
    if (next == null) {
      return [
        if (order.books.isNotEmpty)
          text(
            words.librarySeriesAllFinished,
            PhoneText.body.size,
            tracking: -.3,
            align: _align,
          ),
      ];
    }
    return [
      if (_label(context, next) case final label?)
        ReadingButton(
          session,
          next.book!,
          open,
          label: label,
          width: largeText(context) ? null : 250,
        )
      else
        _note(context, words.librarySeriesNoOrder),
      if (order.skipped case final gone?) ...[
        gap(10),
        _note(context, words.libraryVolumeAbsent(gone)),
      ],
    ];
  }

  Widget _note(BuildContext context, String line) => text(
    line,
    PhoneText.second.size,
    color: quietOnTint(context),
    tracking: -.2,
    align: _align,
  );
}

class _Author extends StatelessWidget {
  const _Author(this.name, this.open, {this.beside = false});
  final bool beside;
  final String name;
  final VoidCallback? open;

  @override
  Widget build(BuildContext context) {
    final line = Padding(
      padding: EdgeInsetsDirectional.fromSTEB(beside ? 0 : 10, 8, 10, 8),
      child: Text.rich(
        TextSpan(
          children: [
            TextSpan(text: name),
            if (open != null && !giantText(context)) ...[
              const WidgetSpan(child: SizedBox(width: 4)),
              WidgetSpan(
                alignment: PlaceholderAlignment.middle,
                child: WpGlyph(
                  Icons.chevron_right,
                  size: 15,
                  color: quietOnTint(context),
                ),
              ),
            ],
          ],
        ),
        textAlign: TextAlign.center,
        style: type(
          PhoneText.lead.size,
          optical: true,
          height: 1.15,
          bold: MediaQuery.boldTextOf(context),
          color: Tones.of(context).ink,
        ),
      ),
    );
    return switch (open) {
      final run? => Press(name, run, line, radius: UiCorner.small),
      null => line,
    };
  }
}
