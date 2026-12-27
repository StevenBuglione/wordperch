import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../domain/last_words.dart';
import '../../domain/study_entry.dart' show withoutGaps;
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/whole_words.dart';
import '../front/author_page.dart';
import '../front/held_by_tv.dart';
import '../front/home_opening.dart';
import '../front/parts.dart';
import '../front/resume_watch.dart';
import '../library_session.dart';
import '../shelves.dart';
import 'home_beside.dart';
import 'parts.dart';
import 'room.dart';

class WideOpening extends StatelessWidget {
  const WideOpening(
    this.session,
    this.book, {
    required this.details,
    this.passage,
    this.beside,
    this.read,
    this.listen,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final BookAction details;
  final BookAction? read, listen;
  final String? passage;
  final Widget? beside;

  static double coverHeight(BuildContext context) {
    final page = MediaQuery.sizeOf(context);
    if (displayOf(context).short) return (page.height * .47).clamp(150, 230);
    return page.height > page.width
        ? 372
        : (page.height * .475).clamp(300.0, 470.0);
  }

  static double gapBeside(BuildContext context) => large(context)
      ? 52
      : displayOf(context).short
      ? 28
      : 40;

  static double above(BuildContext context) => large(context)
      ? 22
      : displayOf(context).short
      ? 8
      : 26;

  static bool large(BuildContext context) =>
      !displayOf(context).short &&
      MediaQuery.sizeOf(context).width >= WideRoom.columns;

  static double name(BuildContext context) => large(context)
      ? 46
      : displayOf(context).short
      ? 28
      : 38;

  @override
  Widget build(BuildContext context) {
    final side = WideRoom.sideOf(context);
    final height = coverHeight(context);
    final short = displayOf(context).short;
    return Padding(
      padding: EdgeInsets.fromLTRB(side, above(context), side, 0),
      child: Row(
        spacing: gapBeside(context),
        children: [
          CoverButton(session, book, height, details),
          Expanded(
            child: Align(
              alignment: AlignmentDirectional.centerStart,
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 620),
                child: LayoutBuilder(
                  builder: (context, box) => ListenableBuilder(
                    listenable: Listenable.merge([
                      session.readingSpot,
                      session.tvOffer,
                    ]),
                    builder: (context, _) => _words(
                      context,
                      box.maxWidth,
                      large: large(context),
                      short: short,
                    ),
                  ),
                ),
              ),
            ),
          ),
          if (beside case final more?)
            Transform.translate(
              offset: const Offset(UiEdge.page, 0),
              child: SizedBox(width: HomeBeside.width, child: Measured(more)),
            ),
        ],
      ),
    );
  }

  Widget _words(
    BuildContext context,
    double room, {
    required bool large,
    required bool short,
  }) {
    final spot = session.readingSpot.value;
    final saved = spot?.book.id == book.id ? spot : null;
    final tv = session.tvOffer.holding(book.id);
    final share = tv?.percent ?? (saved == null ? book.share : saved.share);
    final said = tv == null
        ? HomeOpening.standing(context, book, saved)
        : <String>[];
    final stopped = switch (passage) {
      final words? when !short && tv == null && share != null && share > 0 =>
        lastWords(withoutGaps(words), said),
      _ => null,
    };
    final buttons = math.min(room, 330.0);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        Semantics(
          header: true,
          child: WholeWords(
            book.title,
            name(context),
            room: room,
            weight: FontWeight.w700,
            tracking: large ? -1.6 : -1.25,
            height: 1.06,
            lines: 3,
          ),
        ),
        gap(8),
        text(
          {?book.author, ...said}.join('  ·  '),
          PhoneText.body.size,
          tracking: -.35,
          color: Tones.of(context).coverCaption,
        ),
        if (tv != null) ...[gap(8), OnTheTv(tv, centered: false)],
        if (stopped case final words? when words.isNotEmpty) ...[
          gap(large ? 26 : 22),
          text(
            words,
            large ? 22 : 20,
            book: true,
            height: 1.42,
            tracking: -.2,
            lines: 4,
            color: Tones.of(context).ink.withValues(alpha: .86),
          ),
        ],
        gap(
          large
              ? 28
              : short
              ? 16
              : 24,
        ),
        SizedBox(
          width: buttons,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: short ? 14 : 16,
            children: [
              if (share != null && share > 0) PlaceLine(share),
              if (read case final run?)
                ResumeWatch(
                  session,
                  book.id,
                  child: MediaQuery(
                    data: MediaQuery.of(context).copyWith(
                      size: Size(
                        buttons + 40,
                        MediaQuery.sizeOf(context).height,
                      ),
                    ),
                    child: tv == null
                        ? OpeningWays(session, book, run, listen)
                        : TakeOver(session, tv),
                  ),
                ),
            ],
          ),
        ),
      ],
    );
  }
}
