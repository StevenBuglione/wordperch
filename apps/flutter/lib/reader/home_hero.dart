import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../data/reading_settings.dart';
import '../kit.dart';
import '../ui/cover_layout.dart';
import '../ui/scroll_value.dart';
import '../ui/wp_glyph.dart';
import 'artwork.dart';
import 'book_labels.dart';
import 'components.dart';
import 'cover_press.dart';
import 'cover_stage.dart';
import 'device_style.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'phone_book_actions.dart';
import 'reading_spot.dart';

class HomeHero extends StatelessWidget {
  const HomeHero(
    this.session,
    this.book,
    this.details,
    this.read, {
    super.key,
    this.resume,
    this.listen,
    this.passage,
    this.source,
    this.docked = false,
  });
  final LibrarySession session;
  final CatalogBook book;
  final VoidCallback details;
  final VoidCallback? read, listen;
  final FocusNode? resume;
  final String? passage;
  final int? source;
  final bool docked;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final space = d.homeGap;
    final pair = (d.readerChrome && !d.short) && read != null && listen != null;
    final cover = linkedJacket(
      context,
      BookCover(session, book, d.coverHeight(context), lifted: true),
    );
    final art = d.couch
        ? cover
        : CoverPress(session, book, book.title, details, cover);
    final stage = CoverStage(
      progress: d.mobile && !d.short
          ? ValueListenableBuilder(
              valueListenable: session.readingSpot,
              builder: (_, spot, _) => _PositionLabel(
                book,
                saved: spot?.book.id == book.id ? spot : null,
              ),
            )
          : _PositionLabel(book),
      art: _MovingCover(art),
      introduction: _BookIntroduction(
        book,
        d.displayTitle,
        docked || pair ? details : null,
        compact: pair && !docked,
      ),
      actions: docked
          ? null
          : pair
          ? PhoneBookActions(
              session,
              book,
              read: read!,
              listen: listen!,
              home: true,
            )
          : _HomeButtons(session, book, read, details, resume),
      aside: passage != null && !d.mobile
          ? ConstrainedBox(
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
            )
          : null,
    );
    return d.mobile || d.narrow ? _ShelfAnchor(book.id, docked, stage) : stage;
  }
}

class _ShelfAnchor extends StatefulWidget {
  const _ShelfAnchor(this.book, this.docked, this.child);
  final String book;
  final bool docked;
  final Widget child;

  @override
  State<_ShelfAnchor> createState() => _AnchorState();
}

class _AnchorState extends State<_ShelfAnchor> {
  @override
  void didUpdateWidget(_ShelfAnchor oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.book != widget.book || oldWidget.docked == widget.docked) {
      return;
    }
    final scroll = Scrollable.maybeOf(context)?.position;
    final before = context.findRenderObject();
    if (scroll == null ||
        !scroll.hasPixels ||
        scroll.pixels <= 0 ||
        before is! RenderBox ||
        !before.hasSize) {
      return;
    }
    final offset = scroll.pixels;
    final height = before.size.height;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted ||
          !before.attached ||
          !before.hasSize ||
          Scrollable.maybeOf(context)?.position != scroll ||
          !scroll.hasContentDimensions ||
          scroll.pixels != offset ||
          scroll.isScrollingNotifier.value) {
        return;
      }
      final target = (offset + before.size.height - height).clamp(
        scroll.minScrollExtent,
        scroll.maxScrollExtent,
      );
      if ((offset - target).abs() > .5) scroll.jumpTo(target);
    });
  }

  @override
  Widget build(BuildContext context) => widget.child;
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
    final d = displayOf(context);
    final anchored = d.mobile && !d.short;
    return ScrollValue<double>(
      source: position,
      read: () =>
          anchored ? position.pixels.clamp(0.0, 246.0) : position.pixels,
      child: child,
      builder: (_, pixels, art) {
        final scale = Transform.scale(
          alignment: anchored ? Alignment.bottomCenter : Alignment.center,
          scale: 1 - (pixels / 246).clamp(0.0, 1.0) * .12,
          child: art,
        );
        return anchored
            ? scale
            : Transform.translate(
                offset: Offset(0, pixels * .16),
                child: scale,
              );
      },
    );
  }
}

class _BookIntroduction extends StatelessWidget {
  const _BookIntroduction(
    this.book,
    this.size,
    this.details, {
    this.compact = false,
  });
  final bool compact;
  final VoidCallback? details;
  final CatalogBook book;
  final double size;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);

    final words = context.words;
    final alignment = d.sideTitle ? TextAlign.start : TextAlign.center;
    final portraitPhone = d.mobile && !d.short;
    final title = d.readerChrome
        ? PhoneCoverTitle(
            book.title,
            disclosure: portraitPhone && details != null,
          )
        : text(
            book.title,
            size,
            weight: FontWeight.w700,
            tracking: -.85,
            lines: 2,
            height: 1.09,
            align: alignment,
          );
    final subtitle = book.author == null
        ? null
        : text(
            book.author!,
            d.couch
                ? 29
                : d.short
                ? 17
                : d.wide
                ? 21
                : d.readerChrome
                ? 20
                : 18,
            lines: d.readerChrome ? 2 : 1,
            align: alignment,
            tracking: -.4,
          );
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: d.sideTitle
          ? CrossAxisAlignment.start
          : CrossAxisAlignment.center,
      children: [
        Semantics(
          header: true,
          value: compact ? [book.title, ?book.author].join(', ') : null,
          child: details == null
              ? title
              : Press(
                  words.libraryDetails,
                  details!,
                  ConstrainedBox(
                    constraints: const BoxConstraints(minHeight: 44),
                    child: Column(
                      mainAxisSize: MainAxisSize.min,
                      crossAxisAlignment: d.sideTitle
                          ? CrossAxisAlignment.start
                          : CrossAxisAlignment.center,
                      children: [
                        if (portraitPhone)
                          title
                        else
                          Row(
                            mainAxisSize: MainAxisSize.min,
                            children: [
                              if (!d.sideTitle) gap(26),
                              Flexible(child: title),
                              gap(6),
                              WpGlyph(
                                Icons.chevron_right,
                                size: 20,
                                color: Tones.of(context).coverCaption,
                              ),
                            ],
                          ),
                        if (compact && subtitle != null) ...[
                          gap(d.sidePanels ? 7 : 2),
                          subtitle,
                        ],
                      ],
                    ),
                  ),
                  radius: onPhone(context, UiCorner.cell, 10),
                ),
        ),
        if (!compact && subtitle != null) ...[gap(4), subtitle],
      ],
    );
  }
}

class _PositionLabel extends StatelessWidget {
  const _PositionLabel(this.book, {this.saved});
  final ReadingSpot? saved;
  final CatalogBook book;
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
    final chapter = saved?.chapter ?? book.chapter;
    final progress = saved?.percent ?? book.percent;
    final caption = d.progressCaption(context, [
      if (chapter != null && (progress > 0 || saved != null)) ...[
        words.libraryChapter(chapter),
        if (progress > 0) words.libraryPercentRead(progress),
      ] else
        ?position,
    ]);
    if (caption.isEmpty) return const SizedBox.shrink();
    return Padding(
      padding: EdgeInsets.only(top: d.sidePanels ? 12 : d.homeGap * .42),
      child: text(
        caption,
        d.couch
            ? 27
            : d.mobile
            ? 16
            : 18,
        lines: d.readerChrome ? null : 1,
        color: Tones.of(context).coverCaption,
        align: d.sideTitle ? TextAlign.start : TextAlign.center,
        phone: PhoneText.body,
      ),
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
    final about = read != null
        ? circle(
            d.mobile ? words.libraryDetails : words.libraryHomeAboutBook,
            Icons.info_outline,
            details,
            size: d.couch
                ? 76
                : phone
                ? 50
                : 46,
          )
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
          final mode = state.connectionState == ConnectionState.waiting
              ? session.returningWay(book.id) ?? state.data ?? ReadingWay.page
              : state.data ?? ReadingWay.page;
          final (label, icon) = readingAction(words, mode, book.percent > 0);
          return action(
            label,
            icon,
            read!,
            caption: book.percent > 0 && mode != ReadingWay.listen
                ? words.libraryBookResume
                : null,
            primary: true,
            prominent: d.mobile,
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
      alignment: d.sideTitle ? WrapAlignment.start : WrapAlignment.center,
      runSpacing: 12,
      children: [primary, about],
    );
  }
}
