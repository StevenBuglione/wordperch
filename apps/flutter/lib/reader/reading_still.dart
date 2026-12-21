import 'package:material_ui/material_ui.dart';

import '../data/reading_settings.dart';
import '../kit.dart';
import 'device_style.dart';
import 'display_options.dart';
import 'focus/canvas.dart';
import 'focus/frame.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'page_body.dart';
import 'page_heading.dart';
import 'page_icons.dart';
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

  @override
  void dispose() {
    reading?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final r = reading, session = widget.session, spot = widget.spot;
    final close = widget.close;
    final focus = spot.way == ReadingWay.focus;
    final top = pageHeadingHeight(context);
    final progress =
        StyleScope.of(
          context,
        )?.settings.chrome.enabled('playerProgress', fallback: false) ??
        false;
    final page = r == null
        ? OpeningPage(spot.book.title, resuming: true, chapter: spot.chapter)
        : ColoredBox(
            color: PageTone.of(r).palette(context).background,
            child: SafeArea(
              child: Column(
                children: [
                  SizedBox(
                    height: top,
                    child: Padding(
                      padding: EdgeInsets.symmetric(
                        horizontal: centerPageHeading(context) ? 118 : 64,
                      ),
                      child: PageHeading(
                        session,
                        spot.book,
                        r,
                        quiet: true,
                        centered: centerPageHeading(context),
                      ),
                    ),
                  ),
                  Expanded(
                    child: PageBody(
                      r,
                      (_) {},
                      still: true,
                      end: const SizedBox.shrink(),
                    ),
                  ),
                  SizedBox(height: progress ? 68 : 45),
                ],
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
        if (close != null)
          Positioned(
            top: focus ? 16 : (top - 44) / 2,
            left: 12,
            child: SafeArea(
              child: focus && r != null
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
                        tint: r == null
                            ? Tones.of(context).ink
                            : PageTone.of(r).palette(context).ink,
                      ),
                    ),
            ),
          ),
      ],
    );
  }
}
