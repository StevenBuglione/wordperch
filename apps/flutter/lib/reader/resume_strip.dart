import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../data/reading_settings.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'artwork.dart';
import 'book_standing.dart';
import 'chapter_name.dart';
import 'device_style.dart';
import 'held_bar.dart';
import 'held_book.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'navigation_ask.dart';
import 'portrait_dock.dart';
import 'reading_lift.dart';
import 'reading_spot.dart';
import 'reading_still.dart';
import 'shelf_player.dart';

class ResumeStrip extends ShelfPlayer {
  const ResumeStrip(
    this.session,
    this.spot,
    this.open,
    this.dismiss, {
    required this.choose,
    this.ask,
    this.tv,
    this.collapse = 0,
    super.key,
  });

  final LibrarySession session;
  final ReadingSpot spot;
  final ValueChanged<ReadingLaunch> open;
  final VoidCallback dismiss;
  final ValueChanged<HeldMove> choose;
  final void Function(CatalogBook?, String?)? ask;
  final VoidCallback? tv;
  final double collapse;

  @override
  String get restingBook => spot.book.id;
  @override
  Widget atCollapse(double fraction) => ResumeStrip(
    session,
    spot,
    open,
    dismiss,
    choose: choose,
    ask: ask,
    tv: tv,
    collapse: fraction,
    key: key,
  );

  @override
  Widget build(BuildContext context) {
    ReadingStill.preparePage(context, session, spot);
    final w = context.words;
    final book = spot.book;
    final mode = switch (spot.way) {
      ReadingWay.page => w.settingsPage,
      ReadingWay.focus => w.settingsFocus,
      ReadingWay.listen => w.settingsListen,
    };
    final chapter = namedChapter(w, spot.chapter, spot.chapterTitle);
    final pace = [
      if (spot.wpm case final speed?)
        w.readerWpm(speed)
      else if (spot.percent > 0 || chapter == null)
        spot.here ? '${spot.percent}%' : w.readSoFarShort(book),
    ].join();
    final description = [?chapter, if (pace.isNotEmpty) pace].join(' · ');
    Widget quiet(String words) => text(
      words,
      14,
      lines: 1,
      height: 1.16,
      color: GlassSurface.quiet(context, Tones.of(context).coverCaption),
      phone: PhoneText.note,
    );
    void launch([Rect? release]) {
      final render = context.findRenderObject();
      if (render is RenderBox && render.hasSize) {
        final dock = render.localToGlobal(Offset.zero) & render.size;
        open(ReadingLaunch(dock, release ?? dock, spot));
      }
    }

    final extra = ask;
    final preview = ReadingStill(session, spot, key: ObjectKey(spot));
    Widget row({
      VoidCallback? choices,
      bool jacket = true,
    }) => MediaQuery.withClampedTextScaling(
      maxScaleFactor: 1.35,
      child: SizedBox(
        height: PortraitDock.height,
        child: Row(
          children: [
            Expanded(
              child: Press(
                '${w.appResumeBook(book.title)}, $mode, $description',
                launch,
                Padding(
                  padding: const EdgeInsetsDirectional.only(start: 12, end: 14),
                  child: Row(
                    spacing: 10,
                    children: [
                      if (jacket)
                        SizedBox.fromSize(
                          size: PortraitDock.seat,
                          child: Center(
                            child: BookCover(
                              session,
                              book,
                              PortraitDock.seat.height,
                              cut: CoverCut.seated,
                            ),
                          ),
                        )
                      else
                        SizedBox.fromSize(size: PortraitDock.seat),
                      Expanded(
                        child: Column(
                          mainAxisAlignment: MainAxisAlignment.center,
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Flexible(
                              child: text(
                                book.title,
                                17 - collapse,
                                weight: FontWeight.w600,
                                lines: 1,
                                height: 1.15,
                                tracking: -.32,
                              ),
                            ),
                            if (MediaQuery.textScalerOf(context).scale(1) <
                                1.35)
                              Flexible(
                                child: chapter == null
                                    ? quiet(pace)
                                    : Row(
                                        children: [
                                          Flexible(child: quiet(chapter)),
                                          if (pace.isNotEmpty)
                                            quiet(' · $pace'),
                                        ],
                                      ),
                              ),
                          ],
                        ),
                      ),
                      Row(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          if (tv == null &&
                              collapse < 1 &&
                              MediaQuery.textScalerOf(context).scale(1) < 1.35)
                            ClipRect(
                              child: Align(
                                alignment: AlignmentDirectional.centerEnd,
                                widthFactor: 1 - collapse,
                                child: Opacity(
                                  opacity: (1 - 2 * collapse).clamp(0, 1),
                                  child: Padding(
                                    padding: const EdgeInsetsDirectional.only(
                                      end: 8,
                                    ),
                                    child: ConstrainedBox(
                                      constraints: const BoxConstraints(
                                        maxWidth: 64,
                                      ),
                                      child: text(
                                        mode,
                                        14,
                                        lines: 1,
                                        weight: FontWeight.w600,
                                        phone: PhoneText.note,
                                      ),
                                    ),
                                  ),
                                ),
                              ),
                            ),
                          if (tv == null)
                            WpGlyph(
                              Icons.keyboard_arrow_up,
                              color: Tones.of(context).ink,
                              size: 24,
                            ),
                        ],
                      ),
                    ],
                  ),
                ),
                grow: false,
                held: choices,
              ),
            ),
            if (tv case final open?)
              Press(
                w.withTvTitle,
                open,
                SizedBox.square(
                  dimension: PortraitDock.height,
                  child: Center(
                    child: WpGlyph(
                      Icons.tv,
                      size: 21,
                      color: Tones.of(context).ink,
                    ),
                  ),
                ),
                feel: true,
              ),
            if (extra != null && collapse < 1)
              IgnorePointer(
                ignoring: collapse > 0,
                child: ClipRect(
                  child: Align(
                    widthFactor: 1 - collapse,
                    child: NavigationAsk(extra, book: book),
                  ),
                ),
              ),
          ],
        ),
      ),
    );
    return HeldBar(
      HeldBook.spot(session, spot, StyleScope.pace(context)),
      inset: 12,
      row: row(jacket: false),
      bar: (choices) => ReadingLift(
        open: open,
        spot: spot,
        preview: preview,
        dismiss: dismiss,
        child: GlassSurface.dock(child: row(choices: choices)),
      ),
      lifted: (lift) => ReadingGlimpse(
        spot,
        preview,
        frame: lift.frame,
        corner: lift.corner,
        shown: const Interval(.2, 1).transform(lift.carried),
        glass: lift.finished,
      ),
      open: launch,
      choose: choose,
    );
  }
}
