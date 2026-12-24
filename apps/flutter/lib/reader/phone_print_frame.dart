import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/adaptive.dart';
import '../ui/ground.dart';
import 'chat/phone_passage.dart';
import 'i18n/language.dart';
import 'phone_print_strip.dart';
import 'print_controller.dart';

class PhonePrintFrame extends StatelessWidget {
  const PhonePrintFrame({
    required this.controller,
    required this.title,
    required this.previews,
    required this.rtl,
    required this.close,
    required this.bookmarks,
    required this.settings,
    required this.toggleMark,
    required this.zoom,
    required this.fit,
    required this.previous,
    required this.next,
    required this.child,
    this.music,
    super.key,
  });
  final PrintController controller;
  final String title;
  final PagePreviews previews;
  final bool rtl;
  final VoidCallback close, bookmarks, toggleMark, zoom;
  final VoidCallback? previous, next, fit;
  final ValueChanged<BuildContext>? settings;
  final Widget child;
  final Widget? music;

  @override
  Widget build(BuildContext context) {
    final p = controller;
    final short = displayOf(context).short;
    final safe = MediaQuery.paddingOf(context);
    final w = context.words;
    final pages = p.layout.pages.length;
    final direction = rtl ? TextDirection.rtl : TextDirection.ltr;
    Widget button(String label, IconData icon, VoidCallback run) =>
        circle(label, icon, run, flat: true);
    Widget glass(Widget child) => GlassSurface(overArtwork: true, child: child);
    Widget reveal(double dy, Widget child) => IgnorePointer(
      ignoring: !p.bars,
      child: ExcludeFocus(
        excluding: !p.bars,
        child: AnimatedSlide(
          duration: motion(context, 265),
          curve: curve,
          offset: p.bars ? Offset.zero : Offset(0, dy),
          child: AnimatedOpacity(
            duration: motion(context, p.bars ? 215 : 155),
            opacity: p.bars ? 1 : 0,
            child: child,
          ),
        ),
      ),
    );
    return ToneGround(
      phoneCanvas,
      child: ToneScope(
        Tones.of(context) == Tones.contrast ? Tones.contrast : Tones.phoneDark,
        child: Stack(
          fit: StackFit.expand,
          children: [
            child,
            Positioned(
              top: safe.top + 10,
              left: 14,
              right: 14,
              child: reveal(
                -.35,
                Column(
                  crossAxisAlignment: CrossAxisAlignment.end,
                  children: [
                    Row(
                      children: [
                        glass(button(w.clientCloseBook, Icons.close, close)),
                        if (!p.end) ...[
                          gap(10),
                          glass(
                            button(
                              w.readerBookmarks,
                              Icons.format_list_bulleted,
                              bookmarks,
                            ),
                          ),
                          Expanded(
                            child: short
                                ? Padding(
                                    padding: const EdgeInsets.symmetric(
                                      horizontal: 14,
                                    ),
                                    child: Center(
                                      child: glass(
                                        _PageTitle(title, p.page + 1, pages),
                                      ),
                                    ),
                                  )
                                : const SizedBox.shrink(),
                          ),
                          glass(
                            Row(
                              mainAxisSize: MainAxisSize.min,
                              children: [
                                if (short) ?music,
                                if (fit != null)
                                  button(
                                    p.fit ? w.clientFitWidth : w.clientFitPage,
                                    p.fit
                                        ? Icons.fit_screen
                                        : Icons.aspect_ratio,
                                    fit!,
                                  ),
                                if (settings case final show?)
                                  Builder(
                                    builder: (anchor) => button(
                                      p.layout.comic
                                          ? w.readerDisplay
                                          : w.clientTextView,
                                      p.layout.comic
                                          ? Icons.tune
                                          : Icons.text_fields,
                                      () => show(anchor),
                                    ),
                                  ),
                                button(
                                  p.zoom >= 3
                                      ? w.clientResetZoom
                                      : w.clientZoomIn,
                                  p.zoom >= 3 ? Icons.zoom_out : Icons.zoom_in,
                                  zoom,
                                ),
                                ListenableBuilder(
                                  listenable: p.places,
                                  builder: (_, _) => p.here.isNotEmpty
                                      ? button(
                                          w.readerRemoveBookmark,
                                          Icons.bookmark,
                                          toggleMark,
                                        )
                                      : button(
                                          w.clientAddBookmark,
                                          Icons.bookmark_border,
                                          toggleMark,
                                        ),
                                ),
                              ],
                            ),
                          ),
                        ],
                      ],
                    ),
                    if (PhoneQuestionSlot.of(context) case final bar?) ...[
                      gap(6),
                      bar,
                    ],
                    if (!p.end && !short) ...[
                      gap(9),
                      Row(
                        mainAxisSize: MainAxisSize.min,
                        spacing: 10,
                        children: [
                          if (music case final button?) glass(button),
                          Semantics(
                            header: true,
                            label:
                                '$title, ${w.readerOriginalPageOf(p.page + 1, pages)}',
                            excludeSemantics: true,
                            child: glass(
                              Padding(
                                padding: const EdgeInsets.symmetric(
                                  horizontal: 12,
                                  vertical: 5,
                                ),
                                child: text(
                                  '${p.page + 1} / $pages',
                                  14,
                                  weight: FontWeight.w600,
                                  phone: PhoneText.second,
                                ),
                              ),
                            ),
                          ),
                        ],
                      ),
                    ],
                  ],
                ),
              ),
            ),
            if (pages > 1 || p.end)
              Positioned(
                bottom: safe.bottom + 8,
                left: 22,
                right: 22,
                child: reveal(
                  .58,
                  Center(
                    child: Directionality(
                      textDirection: direction,
                      child: glass(
                        Row(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            if (previous != null)
                              button(
                                w.tvRemotePreviousPage,
                                rtl ? Icons.chevron_right : Icons.chevron_left,
                                previous!,
                              )
                            else
                              const SizedBox(width: 44),
                            if (!p.end)
                              Flexible(
                                child: SizedBox(
                                  width: (pages * 43.0).clamp(129, 246),
                                  child: PhonePrintStrip(
                                    current: p.page,
                                    count: pages,
                                    previews: previews,
                                    go: p.to,
                                  ),
                                ),
                              ),
                            if (next != null)
                              button(
                                w.tvRemoteNextPage,
                                rtl ? Icons.chevron_left : Icons.chevron_right,
                                next!,
                              )
                            else if (!p.end)
                              const SizedBox(width: 44),
                          ],
                        ),
                      ),
                    ),
                  ),
                ),
              ),
          ],
        ),
      ),
    );
  }
}

class _PageTitle extends StatelessWidget {
  const _PageTitle(this.title, this.number, this.count);
  final String title;
  final int number, count;
  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
      child: LayoutBuilder(
        builder: (context, box) {
          final showTitle =
              box.maxWidth >= MediaQuery.textScalerOf(context).scale(180);
          final position = text(
            '$number / $count',
            15,
            weight: FontWeight.w600,
            lines: 1,
          );
          if (!showTitle) return position;
          return Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Flexible(
                child: text(title, 15, lines: 1, weight: FontWeight.w600),
              ),
              text('  ·  ', 15),
              position,
            ],
          );
        },
      ),
    );
  }
}
