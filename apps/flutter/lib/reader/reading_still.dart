import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../data/reading_settings.dart';
import '../kit.dart';
import 'corners/host.dart';
import 'corners/room.dart';
import 'display_options.dart';
import 'focus/canvas.dart';
import 'focus/frame.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'page_body.dart';
import 'page_format.dart';
import 'page_heading.dart';
import 'page_icons.dart';
import 'page_room.dart';
import 'phone_reading_page.dart';
import 'player_pull.dart';
import 'quiet_page.dart';
import 'reading_dock.dart';
import 'reading_session.dart';
import 'reading_spot.dart';

class ReadingStill extends StatefulWidget {
  const ReadingStill(this.session, this.spot, {this.close, super.key});
  final LibrarySession session;
  final ReadingSpot spot;
  final VoidCallback? close;

  static void preparePage(
    BuildContext context,
    LibrarySession session,
    ReadingSpot spot,
  ) {
    final chapter = spot.ready;
    if (spot.way != ReadingWay.page ||
        chapter == null ||
        chapter.pages.current != null ||
        chapter.source.isEmpty) {
      return;
    }
    final viewport = MediaQuery.of(Navigator.of(context).context);
    final height =
        viewport.size.height -
        viewport.padding.vertical -
        (pageMeetsEdges(context)
            ? CornerRoom.of(context).top - viewport.padding.top
            : pageHeadingHeight(context)) -
        pageBottomInset(
          context,
          paged: pagesTurn(context, chapter.look),
          safeBottom: viewport.padding.bottom,
        );
    final r = ReadingSession.still(session.api, session.reader.id, chapter);
    try {
      final format = PageFormat(context, r);
      final width =
          math.min(
            format.maxWidth,
            viewport.size.width - viewport.padding.horizontal,
          ) -
          2 * format.inset;
      if (height < 50 || width < 30 || format.columns != 1) return;
      final page = format.resolve(Size(width, height));
      final continuous = format.continuous;
      Future<void> prepare() async {
        final binding = WidgetsBinding.instance;
        await binding.endOfFrame;
        while (context.mounted &&
            session.readingSpot.value == spot &&
            chapter.pages.current == page) {
          if (binding.transientCallbackCount > 0) {
            await binding.endOfFrame;
          } else {
            if (page.prepareStep(chapter.offset, continuous: continuous)) {
              return;
            }
            await Future<void>.delayed(Duration.zero);
          }
        }
      }

      unawaited(prepare());
    } finally {
      r.dispose();
    }
  }

  @override
  State<ReadingStill> createState() => _ReadingStill();
}

class _ReadingStill extends State<ReadingStill> {
  late final reading = switch (widget.spot.ready) {
    final chapter? => ReadingSession.still(
      widget.session.api,
      widget.session.reader.id,
      chapter,
    ),
    null => null,
  };

  @override
  void initState() {
    super.initState();
    if (reading != null) ReaderRoute.wordsCame(this);
  }

  @override
  void dispose() {
    reading?.dispose();
    super.dispose();
  }

  Widget _phone(ReadingSession r, Widget page) =>
      PhoneReadingPage(r: r, shown: true, child: page);

  Widget _corners(ReadingSession r) => CornersHost(
    widget.session,
    widget.spot.book,
    r,
    places: null,
    shown: true,
    acts: CornerActs(
      close: () {},
      reveal: () {},
      hide: () {},
      contents: () {},
      places: () {},
      find: () {},
    ),
  );

  @override
  Widget build(BuildContext context) {
    final r = reading, session = widget.session, spot = widget.spot;
    final close = widget.close;
    final focus = spot.way == ReadingWay.focus;
    final top = pageHeadingHeight(context);
    final edges = pageMeetsEdges(context);
    Widget body(ReadingSession r) =>
        PageBody(r, (_) {}, still: true, end: const SizedBox.shrink());
    final page = r == null
        ? OpeningPage(spot.book.title, resuming: true, chapter: spot.chapter)
        : ColoredBox(
            color: PageTone.of(context, r).palette(context).background,
            child: SafeArea(
              top: !edges,
              bottom: !edges,
              child: edges
                  ? _phone(r, body(r))
                  : QuietPage(
                      session,
                      spot.book,
                      r,
                      back: () {},
                      display: () {},
                      switchModes: () {},
                      child: body(r),
                    ),
            ),
          );
    return Stack(
      fit: StackFit.expand,
      children: [
        ExcludeFocus(
          child: ExcludeSemantics(
            child: IgnorePointer(
              child: focus
                  ? MobileFocusCanvas(
                      session,
                      spot.book,
                      r,
                      playing: false,
                      child: r == null
                          ? const SizedBox.expand()
                          : SafeArea(
                              child: FocusFrame(
                                session,
                                spot.book,
                                r,
                                close: () {},
                                busy: false,
                                dock: ({display}) => ReadingDock(
                                  r,
                                  contents: () {},
                                  display: display,
                                  xray: session.reader.canAsk ? () {} : null,
                                  ask: session.reader.canAsk && !session.offline
                                      ? () {}
                                      : null,
                                ),
                              ),
                            ),
                    )
                  : page,
            ),
          ),
        ),
        if (r != null && edges)
          ExcludeFocus(
            child: ExcludeSemantics(child: IgnorePointer(child: _corners(r))),
          ),
        if (close != null)
          Positioned(
            top: focus ? 16 : (top - 44) / 2,
            left: focus || edges ? 12 : 10,
            child: SafeArea(
              child: r != null
                  ? Press(
                      context.words.clientCloseBook,
                      close,
                      const SizedBox.square(dimension: 44),
                    )
                  : GlassSurface(
                      child: pageButton(
                        context.words.clientCloseBook,
                        PageIcon.chevronLeft,
                        close,
                        tint: Tones.of(context).ink,
                      ),
                    ),
            ),
          ),
      ],
    );
  }
}
