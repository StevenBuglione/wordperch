import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../data/reading_settings.dart';
import '../kit.dart';
import '../ui/navigation_mark.dart';
import 'artwork.dart';
import 'book_labels.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'navigation_ask.dart';
import 'portrait_dock.dart';
import 'reading_spot.dart';
import 'shelf_player.dart';

class ResumeStrip extends ShelfPlayer {
  const ResumeStrip(
    this.session,
    this.spot,
    this.open,
    this.dismiss, {
    this.ask,
    this.collapse = 0,
    super.key,
  });

  final LibrarySession session;
  final ReadingSpot spot;
  final ValueChanged<Rect> open;
  final VoidCallback dismiss;
  final void Function(CatalogBook?, String?)? ask;
  final double collapse;

  @override
  Widget atCollapse(double fraction) => ResumeStrip(
    session,
    spot,
    open,
    dismiss,
    ask: ask,
    collapse: fraction,
    key: key,
  );

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final book = spot.book;
    final mode = switch (spot.way) {
      ReadingWay.page => w.settingsPage,
      ReadingWay.focus => w.settingsFocus,
      ReadingWay.listen => w.settingsListen,
    };
    final description = [
      if (spot.chapter case final number?) w.libraryChapter(number),
      if (spot.wpm case final speed?)
        w.readerWpm(speed)
      else if (spot.percent > 0 || spot.chapter == null)
        '${spot.percent}%',
    ].join(' · ');
    void expand() {
      final render = context.findRenderObject();
      if (render is RenderBox && render.hasSize) {
        open(render.localToGlobal(Offset.zero) & render.size);
      }
    }

    final extra = ask;
    return _PillGesture(
      open: expand,
      dismiss: dismiss,
      child: GlassSurface.dock(
        captioned: true,
        child: SizedBox(
          height: PortraitDock.height,
          child: Row(
            children: [
              Expanded(
                child: Press(
                  '${w.appResumeBook(book.title)}, $mode, $description',
                  expand,
                  Padding(
                    padding: const EdgeInsetsDirectional.only(
                      start: 12,
                      end: 10,
                    ),
                    child: Row(
                      spacing: 10,
                      children: [
                        BookCover(session, book, 35),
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
                                  child: text(
                                    description,
                                    14,
                                    lines: 1,
                                    height: 1.16,
                                    color: Tones.of(context).coverCaption,
                                  ),
                                ),
                            ],
                          ),
                        ),
                        Row(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            if (collapse < 1 &&
                                MediaQuery.textScalerOf(context).scale(1) <
                                    1.35)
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
                                        ),
                                      ),
                                    ),
                                  ),
                                ),
                              ),
                            NavigationMark(
                              readingAction(w, spot.way, true).$2,
                              Tones.of(context).ink,
                              20,
                            ),
                          ],
                        ),
                      ],
                    ),
                  ),
                  grow: false,
                ),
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
      ),
    );
  }
}

class _PillGesture extends StatefulWidget {
  const _PillGesture({
    required this.child,
    required this.open,
    required this.dismiss,
  });
  final Widget child;
  final VoidCallback open, dismiss;
  @override
  State<_PillGesture> createState() => _PillGestureState();
}

class _PillGestureState extends State<_PillGesture> {
  double distance = 0;
  void reset() => setState(() => distance = 0);
  @override
  Widget build(BuildContext context) => GestureDetector(
    behavior: HitTestBehavior.opaque,
    excludeFromSemantics: true,
    onVerticalDragStart: (_) => reset(),
    onVerticalDragUpdate: (e) => setState(() => distance += e.delta.dy),
    onVerticalDragCancel: reset,
    onVerticalDragEnd: (e) {
      final movement = distance + (e.primaryVelocity ?? 0) * .06;
      reset();
      if (movement < -36) widget.open();
      if (movement > 36) widget.dismiss();
    },
    child: AnimatedSlide(
      offset: Offset(
        0,
        MediaQuery.disableAnimationsOf(context)
            ? 0
            : (distance / 96).clamp(-.8, .35),
      ),
      duration: distance == 0 ? motion(context, 190) : Duration.zero,
      curve: Curves.easeOutCubic,
      child: widget.child,
    ),
  );
}
