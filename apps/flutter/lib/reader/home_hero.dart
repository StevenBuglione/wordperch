import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import '../data/catalog.dart';
import '../data/reading_settings.dart';
import '../kit.dart';
import 'artwork.dart';
import 'components.dart';
import 'device_style.dart';
import 'i18n/language.dart';
import 'library_session.dart';

/// The server chooses this book. A cover opens its details, while the main
/// action opens the reader in the last mode chosen for this book.
class HomeHero extends StatelessWidget {
  const HomeHero(
    this.session,
    this.book,
    this.details,
    this.read, {
    super.key,
    this.resume,
    this.passage,
    this.source,
  });
  final LibrarySession session;
  final CatalogBook book;
  final VoidCallback details;
  final VoidCallback? read;
  final FocusNode? resume;
  final String? passage;
  final int? source;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final tv = d.couch;
    final web = !tv && kIsWeb && d.w >= 1100;
    final narrow = !tv && d.w < 880;
    final scale = tv ? math.min(1.0, d.w / 1920) : 1.0;
    final coverHeight = tv
        ? 540 * scale
        : d.short
        ? 166.0
        : d.mobile
        ? 246.0
        : narrow
        ? 262.0
        : web
        ? 439.0
        : 375.0;
    final cover = BookCover(session, book, coverHeight, lifted: true);
    final art = tv ? cover : Press(book.title, details, cover, radius: 10);
    final size = tv
        ? (book.title.length <= 16
                  ? 132.0
                  : book.title.length <= 28
                  ? 100.0
                  : 84.0) *
              scale
        : d.short
        ? 32.0
        : d.mobile
        ? 44.0
        : narrow
        ? 46.0
        : web
        ? 74.0
        : 68.0;
    final intro = _BookIntroduction(book, size, passage, source);
    final controls = _HomeButtons(session, book, read, details, resume);

    if (d.mobile && !d.short) {
      return Padding(
        padding: const EdgeInsets.fromLTRB(20, 40, 20, 4),
        child: Column(
          children: [_MovingCover(art), gap(15), intro, gap(23), controls],
        ),
      );
    }
    if (d.short) {
      return Padding(
        padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 14),
        child: Row(
          children: [
            art,
            gap(24),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [intro, gap(16), controls],
              ),
            ),
          ],
        ),
      );
    }

    // The tab strip already occupies the top of the viewport.
    final margin = tv
        ? 90 * scale
        : web
        ? d.w * .05
        : 40.0;
    final artTop = tv
        ? 170 * scale - 102
        : web
        ? 43.0
        : 10.0;
    final copyTop = tv
        ? (book.title.length > 16
                      ? 150
                      : passage == null
                      ? 246
                      : 190) *
                  scale -
              102
        : web
        ? (passage == null ? 122.0 : 58.0)
        : (passage == null ? 70.0 : 30.0);
    return Padding(
      padding: EdgeInsets.fromLTRB(
        margin,
        0,
        tv ? 210 * scale : margin,
        tv ? 0 : 16,
      ),
      child: ConstrainedBox(
        constraints: BoxConstraints(
          minHeight: tv
              ? 604 * scale
              : web
              ? 482
              : 385,
        ),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Expanded(
              child: Padding(
                padding: EdgeInsets.only(top: math.max(12, copyTop)),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    intro,
                    gap(
                      tv
                          ? 32
                          : passage != null
                          ? 30
                          : 24,
                    ),
                    controls,
                  ],
                ),
              ),
            ),
            gap(tv ? 80 * scale : 32),
            Padding(
              padding: EdgeInsets.only(top: math.max(0, artTop)),
              child: art,
            ),
          ],
        ),
      ),
    );
  }
}

class _MovingCover extends StatelessWidget {
  const _MovingCover(this.child);
  final Widget child;
  @override
  Widget build(BuildContext context) {
    final position = Scrollable.maybeOf(context)?.position;
    if (position == null || MediaQuery.disableAnimationsOf(context)) {
      return child;
    }
    return AnimatedBuilder(
      animation: position,
      child: child,
      builder: (_, art) {
        final fraction = (position.pixels / 246).clamp(0.0, 1.0);
        return Transform.translate(
          offset: Offset(0, position.pixels * .16),
          child: Transform.scale(
            scale: 1 - fraction * .12,
            child: Opacity(opacity: 1 - fraction, child: art),
          ),
        );
      },
    );
  }
}

class _BookIntroduction extends StatelessWidget {
  const _BookIntroduction(this.book, this.size, this.passage, this.source);
  final CatalogBook book;
  final double size;
  final String? passage;
  final int? source;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final centered = d.mobile && !d.short;
    final words = context.words;
    final minutes = StyleScope.pace(
      context,
    ).minutes(book.wordsLeft, book.minutesLeft);
    final time = switch (minutes) {
      null => null,
      < 60 => words.libraryLeftMinutes(minutes),
      _ when minutes % 60 == 0 => words.libraryLeftHours(minutes ~/ 60),
      _ => words.libraryLeftHoursMinutes(minutes ~/ 60, minutes % 60),
    };
    final position = book.chapter != null
        ? time == null
              ? words.libraryChapter(book.chapter)
              : words.libraryChapterAndTime(book.chapter, time)
        : book.percent > 0
        ? words.libraryPercentRead(book.percent)
        : null;
    final narrow = d.w < 370 * MediaQuery.textScalerOf(context).scale(1);
    return Column(
      crossAxisAlignment: centered
          ? CrossAxisAlignment.center
          : CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        Semantics(
          header: true,
          child: text(
            book.title,
            size,
            book: true,
            lines: 2,
            align: centered ? TextAlign.center : TextAlign.start,
            height: 1.02,
          ),
        ),
        if (book.author case final author?) ...[
          gap(d.mobile ? 10 : 14),
          text(
            author,
            d.couch
                ? 32
                : d.mobile
                ? 16
                : 18,
            lines: 1,
          ),
        ],
        if (position != null) ...[
          gap(
            d.couch
                ? 22
                : d.mobile
                ? 10
                : 15,
          ),
          Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              SizedBox(
                width: d.couch
                    ? 150
                    : narrow
                    ? 48
                    : 88,
                child: ClipRRect(
                  borderRadius: BorderRadius.circular(8),
                  child: LinearProgressIndicator(
                    minHeight: d.couch ? 6 : 3,
                    value: book.percent / 100,
                    backgroundColor: Tones.of(
                      context,
                    ).ink.withValues(alpha: .22),
                    color: Tones.of(context).ink,
                  ),
                ),
              ),
              gap(10),
              Flexible(child: text(position, d.couch ? 24 : 15, lines: 2)),
            ],
          ),
        ],
        if (passage != null && !d.mobile) ...[
          gap(18),
          Container(
            constraints: BoxConstraints(maxWidth: d.couch ? 700 : 459),
            padding: EdgeInsets.only(left: d.couch ? 22 : 16),
            decoration: BoxDecoration(
              border: Border(
                left: BorderSide(
                  width: d.couch ? 3 : 2,
                  color: Tones.of(context).ink.withValues(alpha: .32),
                ),
              ),
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  passage!,
                  maxLines: 3,
                  overflow: TextOverflow.ellipsis,
                  style: type(
                    d.couch ? 34 : 22,
                    book: true,
                    color: Tones.of(context).ink,
                    height: 1.35,
                  ).copyWith(fontStyle: FontStyle.italic),
                ),
                gap(6),
                text(
                  source == null
                      ? words.libraryHomeWhereLeftOff
                      : words.libraryHomeWhereLeftOffChapter(source),
                  d.couch ? 24 : 13,
                  color: muted,
                  lines: 1,
                ),
              ],
            ),
          ),
        ],
      ],
    );
  }
}

class _HomeButtons extends StatelessWidget {
  const _HomeButtons(
    this.session,
    this.book,
    this.read,
    this.details,
    this.resume,
  );
  final LibrarySession session;
  final CatalogBook book;
  final VoidCallback? read;
  final VoidCallback details;
  final FocusNode? resume;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final words = context.words;
    final phone = d.mobile && !d.short;
    final narrow = d.w < 370 * MediaQuery.textScalerOf(context).scale(1);
    final about = narrow && phone && read != null
        ? circle(words.libraryDetails, Icons.info_outline, details, size: 50)
        : action(
            d.mobile ? words.libraryDetails : words.libraryHomeAboutBook,
            Icons.info_outline,
            details,
            tv: d.couch,
            size: d.couch
                ? 76
                : phone
                ? 50
                : 46,
          );
    if (read == null) return about;
    final primary = Semantics(
      container: true,
      child: FutureBuilder<ReadingWay>(
        future: session.openingWay(book.id),
        builder: (_, state) {
          final resumeBook = book.percent > 0;
          final (label, icon) = switch (state.data ?? ReadingWay.page) {
            ReadingWay.listen => (
              resumeBook
                  ? words.libraryContinueListening
                  : words.libraryStartListening,
              Icons.headphones,
            ),
            ReadingWay.focus => (
              resumeBook ? words.libraryResumeFocus : words.libraryStartFocus,
              Icons.center_focus_strong,
            ),
            ReadingWay.page => (
              resumeBook
                  ? words.libraryContinueReading
                  : words.libraryStartReading,
              Icons.play_arrow_outlined,
            ),
          };
          return action(
            label,
            icon,
            read!,
            primary: true,
            tv: d.couch,
            first: d.couch,
            focusNode: resume,
            size: d.couch
                ? 76
                : phone
                ? 50
                : 46,
          );
        },
      ),
    );
    if (phone) {
      return Row(
        children: [
          Expanded(child: primary),
          gap(10),
          about,
        ],
      );
    }
    return Wrap(
      spacing: d.couch ? 20 : 12,
      runSpacing: 12,
      children: [primary, about],
    );
  }
}
