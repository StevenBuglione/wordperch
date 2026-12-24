import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../kit.dart';
import '../ui/reader_slider.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'music/dock.dart';
import 'phone_print_frame.dart';
import 'phone_print_strip.dart';
import 'places.dart';
import 'player_pull.dart';
import 'print_controller.dart';
import 'print_image.dart';
import 'print_scroll.dart';
import 'print_spread.dart';
import 'print_tools.dart';
import 'reading_session.dart';

class PrintedReader extends StatefulWidget {
  const PrintedReader(
    this.reader,
    this.session,
    this.book,
    this.places,
    this.close, {
    required this.back,
    super.key,
  });
  final ReadingSession reader;
  final LibrarySession session;
  final CatalogBook book;
  final Places places;
  final Future<void> Function({CatalogBook? next}) close;
  final VoidCallback back;
  @override
  State<PrintedReader> createState() => _PrintedReader();
}

class _PrintedReader extends State<PrintedReader> {
  final previews = PagePreviews();
  late final controller = PrintController(
    widget.reader,
    widget.places,
    widget.session.notes,
    widget.book.id,
  );
  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    controller.preferFullPage =
        displayOf(context).sidePanels && !controller.layout.comic;
  }

  @override
  void dispose() {
    previews.dispose();
    controller.dispose();
    super.dispose();
  }

  Future<void> run(Future<void> Function() fn) async {
    try {
      await fn();
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    }
  }

  Future<void> bookmarks() async {
    final layout = controller.layout;
    final result = await printBookmarks(context, layout, widget.places.items);
    if (result != null && mounted) {
      controller.to(layout.pageOf(result.href, result.offset));
    }
  }

  bool phone(BuildContext c) {
    final d = displayOf(c);
    return d.readerChrome && d.w >= 350;
  }

  Widget image(BuildContext c, int i) {
    final page = printImage(c, i);
    if (!displayOf(c).mobile) return page;
    return ReaderPullRegion(enabled: controller.zoom == 1, child: page);
  }

  Widget printImage(BuildContext c, int i) => PrintImage(
    widget.reader,
    i,
    controller.zoom,
    widget.places,
    controller.highlights,
    (index, range) => run(() async {
      await controller.highlight(index, range);
      if (mounted) toastUnseen(context, context.words.readerHighlighted);
    }),
    key: ValueKey(i),
    preview: phone(c) ? previews.remember : null,
    initial: phone(c) ? previews[i] : null,
  );

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: controller,
    builder: (context, _) {
      final p = controller,
          l = p.layout,
          d = displayOf(context),
          r = widget.reader;
      final size = MediaQuery.sizeOf(context);
      final wide = !d.mobile && size.width > size.height;
      final mode = l.comic ? r.look.comicLayout(wide) : 'scroll';
      final rtl = l.comic && r.look.rightToLeft(l.rtl);
      final scrolling = mode == 'scroll' && !d.couch;
      final views = p.views(mode == 'two' && !d.mobile);
      final current = views.indexWhere((v) => v.contains(p.page));
      final last = current == views.length - 1;
      void turn(int sign) {
        if (p.end) {
          if (sign < 0) p.to(views.last.first);
          return;
        }
        if (sign > 0 && last && l.comic) {
          unawaited(p.finish());
          return;
        }
        if (current + sign >= 0 && current + sign < views.length) {
          p.to(views[current + sign].first);
        }
      }

      if (d.couch) {
        r.turnPage = (next) {
          if (mounted) turn(next ? 1 : -1);
        };
      }
      final end = IssueEnd(r, widget.book, widget.close);
      final barSize = d.couch ? 64.0 : 44.0;
      final framed = scrolling && d.sidePanels && p.fit;
      final safe = MediaQuery.paddingOf(context);
      final body = p.end
          ? end
          : scrolling
          ? PrintScroll(
              layout: l,
              cache: d.narrow && p.zoom == 1
                  ? const ScrollCacheExtent.viewport(1)
                  : null,
              inset: phone(context) && !framed
                  ? EdgeInsets.only(
                      top: safe.top + (d.short ? 62 : 104),
                      bottom: safe.bottom + 72,
                    )
                  : EdgeInsets.zero,
              page: p.page,
              depth: p.depth,
              jump: p.jump,
              onScroll: (i, depth) => p.to(i, at: depth, scrolling: true),
              builder: image,
              fit: p.fit,
              toggleFit: p.toggleFit,
              zoom: p.zoom,
              onZoom: p.scale,
              toggleBars: p.toggleBars,
              end: l.comic
                  ? Center(
                      child: action(
                        context.words.readerComicEnd,
                        Icons.arrow_forward,
                        p.finish,
                      ),
                    )
                  : null,
            )
          : PrintSpread(
              pages: views[current],
              singlePageCount: (d.narrow || d.mobile) && mode == 'single'
                  ? l.pages.length
                  : null,
              rtl: rtl,
              turn: turn,
              toggleBars: p.toggleBars,
              zoom: p.zoom,
              onZoom: p.scale,
              builder: image,
              couch: d.couch,
            );
      void zoom() => p.scale(
        const [1.5, 2.0, 3.0].where((z) => z > p.zoom + .01).firstOrNull ?? 1,
      );
      return CallbackShortcuts(
        bindings: {
          const SingleActivator(LogicalKeyboardKey.escape): widget.back,
          const SingleActivator(LogicalKeyboardKey.pageDown): () => turn(1),
          const SingleActivator(LogicalKeyboardKey.pageUp): () => turn(-1),
          if (scrolling) ...{
            const SingleActivator(LogicalKeyboardKey.arrowLeft): () =>
                turn(rtl ? 1 : -1),
            const SingleActivator(LogicalKeyboardKey.arrowRight): () =>
                turn(rtl ? -1 : 1),
          },
        },
        child: Focus(
          autofocus: scrolling,
          child: phone(context)
              ? MusicButton.slot(
                  r.music,
                  (_, music) => PhonePrintFrame(
                    music: music == null
                        ? null
                        : MusicButton(
                            music,
                            origin: AlignmentDirectional.topEnd,
                          ),
                    controller: p,
                    title: widget.book.title,
                    previews: previews,
                    rtl: rtl,
                    close: widget.close,
                    bookmarks: bookmarks,
                    settings: l.comic
                        ? (anchor) => comicDisplay(anchor, r, wide)
                        : l.hasText
                        ? (_) => run(() => r.showPrinted(false))
                        : null,
                    toggleMark: () => run(p.toggleMark),
                    zoom: zoom,
                    fit: scrolling ? p.toggleFit : null,
                    previous: current > 0 || p.end ? () => turn(-1) : null,
                    next: !p.end && (!last || l.comic) ? () => turn(1) : null,
                    child: Padding(
                      padding: framed
                          ? const EdgeInsets.only(top: 68, bottom: 68)
                          : scrolling && !p.end
                          ? EdgeInsets.zero
                          : safe,
                      child: body,
                    ),
                  ),
                )
              : Column(
                  children: [
                    if (p.bars)
                      Padding(
                        padding: const EdgeInsets.symmetric(
                          horizontal: 8,
                          vertical: 4,
                        ),
                        child: Row(
                          children: [
                            circle(
                              context.words.clientCloseBook,
                              Icons.close,
                              widget.close,
                              flat: true,
                              size: barSize,
                            ),
                            gap(6),
                            Expanded(
                              child: text(
                                widget.book.title,
                                d.couch ? 24 : 16,
                                bold: true,
                                lines: 1,
                                phone: PhoneText.body,
                              ),
                            ),
                            if (!p.end) ...[
                              ListenableBuilder(
                                listenable: widget.places,
                                builder: (c, _) {
                                  final saved = p.here.isNotEmpty;
                                  return circle(
                                    saved
                                        ? context.words.readerRemoveBookmark
                                        : context.words.clientAddBookmark,
                                    saved
                                        ? Icons.bookmark
                                        : Icons.bookmark_outline,
                                    () => run(p.toggleMark),
                                    flat: true,
                                    size: barSize,
                                  );
                                },
                              ),
                              circle(
                                context.words.readerBookmarks,
                                Icons.bookmarks_outlined,
                                bookmarks,
                                flat: true,
                                size: barSize,
                              ),
                              if (l.comic)
                                circle(
                                  context.words.readerDisplay,
                                  Icons.tune,
                                  () => comicDisplay(context, r, wide),
                                  flat: true,
                                  size: barSize,
                                ),
                              if (l.hasText)
                                circle(
                                  context.words.clientTextView,
                                  Icons.text_fields,
                                  () => run(() => r.showPrinted(false)),
                                  flat: true,
                                  size: barSize,
                                ),
                            ],
                          ],
                        ),
                      ),
                    Expanded(child: body),
                    if (p.bars)
                      Center(
                        child: ConstrainedBox(
                          constraints: const BoxConstraints(maxWidth: 740),
                          child: Padding(
                            padding: const EdgeInsets.symmetric(
                              horizontal: 8,
                              vertical: 5,
                            ),
                            child: Row(
                              textDirection: rtl
                                  ? TextDirection.rtl
                                  : TextDirection.ltr,
                              children: [
                                if (current > 0 || p.end)
                                  circle(
                                    context.words.tvRemotePreviousPage,
                                    rtl
                                        ? Icons.chevron_right
                                        : Icons.chevron_left,
                                    () => turn(-1),
                                    flat: true,
                                    size: barSize,
                                  )
                                else
                                  SizedBox(width: barSize),
                                text(
                                  '${p.page + 1} / ${l.pages.length}',
                                  d.couch ? 22 : 14,
                                  phone: PhoneText.second,
                                ),
                                Expanded(
                                  child: l.pages.length > 1 && !p.end
                                      ? Directionality(
                                          textDirection: rtl
                                              ? TextDirection.rtl
                                              : TextDirection.ltr,
                                          child: ReaderSlider(
                                            value: p.page.toDouble(),
                                            max: l.pages.length - 1.0,
                                            divisions: l.pages.length - 1,
                                            label: 'Page',
                                            onChanged: (v) => p.to(v.round()),
                                          ),
                                        )
                                      : const SizedBox.shrink(),
                                ),
                                if (!p.end && (!last || l.comic))
                                  circle(
                                    context.words.tvRemoteNextPage,
                                    rtl
                                        ? Icons.chevron_left
                                        : Icons.chevron_right,
                                    () => turn(1),
                                    flat: true,
                                    size: barSize,
                                  )
                                else
                                  SizedBox(width: barSize),
                                if (!p.end && scrolling)
                                  circle(
                                    p.fit
                                        ? context.words.clientFitWidth
                                        : context.words.clientFitPage,
                                    p.fit
                                        ? Icons.fit_screen
                                        : Icons.aspect_ratio,
                                    p.toggleFit,
                                    flat: true,
                                    size: barSize,
                                  ),
                                if (!p.end)
                                  circle(
                                    p.zoom >= 3
                                        ? context.words.clientResetZoom
                                        : context.words.clientZoomIn,
                                    p.zoom >= 3
                                        ? Icons.zoom_out
                                        : Icons.zoom_in,
                                    zoom,
                                    flat: true,
                                    size: barSize,
                                  ),
                              ],
                            ),
                          ),
                        ),
                      ),
                  ],
                ),
        ),
      );
    },
  );
}
