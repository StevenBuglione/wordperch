import 'package:flutter/material.dart';

import '../data/catalog.dart';
import '../data/reading_settings.dart';
import '../kit.dart';
import '../ui/cover_layout.dart';
import 'artwork.dart';
import 'book_labels.dart';
import 'components.dart';
import 'device_style.dart';
import 'i18n/language.dart';
import 'library_session.dart';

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
    final space = d.homeGap;
    final cover = Hero(
      tag: ('featured', book.id),
      child: BookCover(session, book, d.homeWidth / .704, lifted: true),
    );
    final art = d.couch ? cover : Press(book.title, details, cover, radius: 10);
    return Padding(
      padding: EdgeInsets.fromLTRB(
        16,
        d.mobile && !d.short ? 16 : space,
        16,
        space + 6,
      ),
      child: Column(
        children: [
          _MovingCover(art),
          gap(space),
          _BookIntroduction(book, d.mobile ? 26 : d.homeTitle),
          gap(space),
          _HomeButtons(session, book, read, details, resume),
          if (passage != null && !d.mobile)
            ConstrainedBox(
              constraints: BoxConstraints(maxWidth: d.couch ? 950 : 640),
              child: Padding(
                padding: EdgeInsets.only(top: space),
                child: Semantics(
                  label: source == null
                      ? context.words.libraryHomeWhereLeftOff
                      : context.words.libraryHomeWhereLeftOffChapter(source),
                  child: text(
                    passage!,
                    d.couch ? 23 : 15,
                    lines: 2,
                    align: TextAlign.center,
                    book: true,
                    color: muted,
                  ),
                ),
              ),
            ),
        ],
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
          child: Transform.scale(scale: 1 - fraction * .12, child: art),
        );
      },
    );
  }
}

class _BookIntroduction extends StatelessWidget {
  const _BookIntroduction(this.book, this.size);
  final CatalogBook book;
  final double size;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);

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
    final caption = [if (!d.mobile) ?book.author, ?position].join('  ·  ');
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        Semantics(
          header: true,
          child: text(
            book.title,
            size,
            weight: FontWeight.w700,
            tracking: -.85,
            lines: d.short ? 1 : 2,
            height: 1.09,
            align: TextAlign.center,
          ),
        ),
        if (d.mobile && !d.short && book.author != null) ...[
          gap(4),
          text(book.author!, 18, lines: 1, tracking: -.4),
        ],
        if (caption.isNotEmpty && !d.short) ...[
          gap(d.homeGap * .42),
          text(
            caption,
            d.couch
                ? 27
                : d.mobile
                ? 15
                : 18,
            lines: 1,
            color: muted,
            align: TextAlign.center,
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
    final about = phone && read != null
        ? circle(words.libraryDetails, Icons.info_outline, details, size: 50)
        : action(
            d.mobile ? words.libraryDetails : words.libraryHomeAboutBook,
            Icons.info_outline,
            details,
            caption: words.libraryDetails,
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
          final (label, icon) = readingAction(
            words,
            state.data ?? ReadingWay.page,
            book.percent > 0,
          );
          return action(
            label,
            icon,
            read!,
            caption: book.percent > 0 && state.data != ReadingWay.listen
                ? words.libraryBookResume
                : null,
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
    return Wrap(
      spacing: d.couch ? 20 : 12,
      alignment: WrapAlignment.center,
      runSpacing: 12,
      children: [primary, about],
    );
  }
}
