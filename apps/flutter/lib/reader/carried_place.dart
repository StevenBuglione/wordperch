import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/adaptive.dart';
import '../ui/faded_glass.dart';
import 'display_options.dart';
import 'i18n/language.dart';
import 'page_room.dart';
import 'phone_reading_dock.dart';
import 'reading_session.dart';

class CarriedPlace extends StatefulWidget {
  const CarriedPlace(
    this.r, {
    required this.hidden,
    required this.raised,
    required this.go,
    required this.contents,
    required this.close,
    super.key,
  });
  final ReadingSession r;
  final bool hidden, raised;
  final Future<void> Function(int section, int offset) go;
  final VoidCallback contents, close;
  @override
  State<CarriedPlace> createState() => _CarriedPlaceState();
}

class _CarriedPlaceState extends State<CarriedPlace> {
  late final (int, int) opened = place;
  late (int, int) shown = opened;
  bool moving = false, left = false;
  (int, int) get place => (widget.r.section, widget.r.offset);
  late final bool matched;

  @override
  void initState() {
    super.initState();
    shown = opened;
    matched = widget.r.journal.revision > 0;
    widget.r.addListener(follow);
  }

  @override
  void dispose() {
    widget.r.removeListener(follow);
    super.dispose();
  }

  void follow() {
    if (moving || left) return;
    if (place == shown && !widget.r.playing) {
      setState(() {});
      return;
    }
    left = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) widget.close();
    });
  }

  Future<void> go((int, int) target) async {
    moving = true;
    await widget.go(target.$1, target.$2);
    moving = false;
    if (mounted) setState(() => shown = place);
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final away = shown != opened;
    final (label, run) = opened == (0, 0)
        ? (w.readerContents, widget.contents)
        : away
        ? (w.readerPlaceBackToChapter, () => go(opened))
        : (w.readerPlaceGoToStart, () => go((0, 0)));
    final edges = MediaQuery.viewPaddingOf(context);
    final heading =
        30 * (MediaQuery.textScalerOf(context).scale(1) - 1).clamp(0.0, 1.0);
    final player = widget.r.focus || widget.r.listening;
    final lightPage = !player && pageInk(widget.r).computeLuminance() < .5;
    final tone = lightPage
        ? Tones.paper
        : Tones.of(
            context,
          ).forPhone(increasedContrast: MediaQuery.highContrastOf(context));
    final clear = widget.raised
        ? PhoneReadingDock.heightWithProgress + dockMargin(edges.bottom) + 10
        : showPageProgress(context)
        ? 54.0
        : 14.0;
    return AnimatedPositionedDirectional(
      duration: motion(context, 200),
      curve: Curves.easeOutCubic,
      start: 14,
      end: 14,
      top: player ? edges.top + 64 + heading : null,
      bottom: player ? null : edges.bottom + clear,
      child: ToneScope(
        tone,
        child: IgnorePointer(
          ignoring: widget.hidden,
          child: FadedGlass.towards(
            widget.hidden ? 0 : 1,
            duration: motion(context, 160),
            child: Semantics(
              liveRegion: true,
              container: true,
              child: Material(
                type: MaterialType.transparency,
                child: GlassSurface(
                  radius: 26,
                  child: Padding(
                    padding: const EdgeInsetsDirectional.fromSTEB(20, 8, 6, 8),
                    child: Column(
                      mainAxisSize: MainAxisSize.min,
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Row(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Expanded(
                              child: Padding(
                                padding: const EdgeInsets.only(top: 10),
                                child: Column(
                                  crossAxisAlignment: CrossAxisAlignment.start,
                                  spacing: 3,
                                  children: [
                                    text(
                                      w.readerPlaceOtherEdition,
                                      16,
                                      weight: FontWeight.w600,
                                      phone: PhoneText.body,
                                    ),
                                    text(
                                      !matched
                                          ? w.readerPlaceNoChapter
                                          : away
                                          ? w.readerPlaceAtBeginning
                                          : w.readerPlaceSameChapter,
                                      15,
                                      color: muted,
                                    ),
                                  ],
                                ),
                              ),
                            ),
                            circle(
                              w.commonClose,
                              Icons.close,
                              widget.close,
                              flat: true,
                              size: 44,
                            ),
                          ],
                        ),
                        TextButton(
                          onPressed: run,
                          style: TextButton.styleFrom(
                            padding: EdgeInsets.zero,
                            minimumSize: const Size(44, 44),
                            foregroundColor: tone.accent,
                            alignment: AlignmentDirectional.centerStart,
                            textStyle: type(
                              onPhone(context, 17, 16),
                              weight: FontWeight.w600,
                            ),
                          ),
                          child: Text(label),
                        ),
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
