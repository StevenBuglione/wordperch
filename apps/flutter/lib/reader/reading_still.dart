import 'package:material_ui/material_ui.dart';

import '../data/reading_settings.dart';
import '../kit.dart';
import 'corners/host.dart';
import 'display_options.dart';
import 'focus/canvas.dart';
import 'focus/frame.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'page_body.dart';
import 'page_heading.dart';
import 'page_icons.dart';
import 'page_room.dart';
import 'pages_ready.dart';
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

  bool? _known;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final r = reading;
    if (_known != null || r == null) return;
    _known = PagesReady.begin(context, r);
    if (_known == true) return ReaderRoute.wordsCame(this);
    WidgetsBinding.instance.addPostFrameCallback((_) async {
      if (mounted) await PagesReady.open(context, r);
      if (!mounted) return;
      setState(() => _known = true);
      ReaderRoute.wordsCame(this);
    });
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
    Widget body(ReadingSession r) => _known == false
        ? const SizedBox.expand()
        : PageBody(r, (_) {}, still: true, end: const SizedBox.shrink());
    final page = r == null
        ? OpeningPage(
            spot.book.title,
            resuming: true,
            chapter: spot.chapterSaid,
          )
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
