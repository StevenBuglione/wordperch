import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'page_modes.dart';
import 'phone_reading_dock.dart';
import 'reading_session.dart';

class ReadingDock extends StatefulWidget {
  const ReadingDock(
    this.reader, {
    super.key,
    required this.contents,
    this.ask,
    this.xray,
    this.talk,
    this.display,
    this.chooseMode,
    this.close,
    this.initiallyChoosing = false,
    this.progress,
    this.choosing,
    this.resting = false,
  });
  final ReadingSession reader;
  final VoidCallback contents;
  final VoidCallback? ask, xray, talk, chooseMode, close;
  final ValueChanged<BuildContext>? display;
  final bool initiallyChoosing, resting;
  final VoidCallback? choosing;
  final Widget? progress;
  @override
  State<ReadingDock> createState() => _ReadingDock();
}

class _ReadingDock extends State<ReadingDock> {
  late bool choosing = widget.initiallyChoosing;

  void choose(bool open) {
    choosing = open;
    widget.reader.openOver.show(
      this,
      open: open,
      close: () => setState(() => choosing = false),
    );
  }

  @override
  void dispose() {
    widget.reader.openOver.forget(this);
    super.dispose();
  }

  @override
  void didUpdateWidget(ReadingDock old) {
    super.didUpdateWidget(old);
    if (widget.resting) choose(false);
  }

  @override
  Widget build(BuildContext context) {
    final r = widget.reader, w = context.words, tones = Tones.of(context);
    final d = displayOf(context);
    final active = r.listening
        ? w.settingsListen
        : r.focus
        ? w.settingsFocus
        : w.settingsPage;
    final items = <(String, IconData, ValueChanged<BuildContext>)>[
      (w.readerContents, Icons.list, (_) => widget.contents()),
      if (widget.ask case final ask?)
        (w.readerAsk, Icons.chat_bubble_outline_rounded, (_) => ask()),
    ];
    void dismiss() {
      setState(() => choose(false));
      widget.close?.call();
    }

    void toggle() {
      if (!choosing && r.focus) {
        r.stopVoice?.call();
        r.pause();
      }
      setState(() => choose(!choosing));
      if (choosing) widget.choosing?.call();
    }

    if (d.short && r.focus && !r.listening && choosing) {
      return TapRegion(
        onTapOutside: (_) => toggle(),
        child: PageModes(r, dismiss),
      );
    }
    if (!r.listening && (!d.short || widget.progress != null)) {
      return TapRegion(
        groupId: r,
        onTapOutside: choosing ? (_) => toggle() : null,
        child: PhoneReadingDock(
          reader: r,
          active: active,
          actions: [
            for (final (label, icon, run) in items)
              (
                label,
                icon,
                (anchor) {
                  if (choosing) toggle();
                  run(anchor);
                },
              ),
          ],
          choosing: choosing,
          toggle: toggle,
          dismiss: dismiss,
          progress: widget.progress,
        ),
      );
    }
    return LayoutBuilder(
      builder: (context, box) {
        final wide = box.maxWidth >= 540;
        const height = 44.0;
        final pill = GlassSurface(
          child: Padding(
            padding: EdgeInsets.symmetric(
              horizontal: wide ? 12 : 5,
              vertical: 5,
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              spacing: wide
                  ? 10
                  : widget.display != null && box.maxWidth >= 350
                  ? 7
                  : 2,
              children: [
                Press(
                  w.clientReadingMode,
                  d.short && r.focus && !r.listening
                      ? toggle
                      : widget.chooseMode ?? toggle,
                  Container(
                    height: height,
                    alignment: Alignment.center,
                    padding: const EdgeInsets.symmetric(horizontal: 10),
                    decoration: pane(fill: tones.control),
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        text(active, 15, bold: true, lines: 1),
                        gap(4),
                        WpGlyph(
                          choosing ? Icons.expand_less : Icons.expand_more,
                          size: 17,
                          color: tones.secondary,
                        ),
                      ],
                    ),
                  ),
                ),
                for (final item in items)
                  if (wide)
                    Press(
                      item.$1,
                      () => item.$3(context),
                      SizedBox(
                        height: height,
                        child: Row(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            WpGlyph(
                              item.$2,
                              size: 20,
                              color: d.short && r.focus && !r.listening
                                  ? tones.ink
                                  : null,
                            ),
                            gap(7),
                            text(item.$1, 15, weight: FontWeight.w600),
                          ],
                        ),
                      ),
                    )
                  else
                    Builder(
                      builder: (anchor) => circle(
                        item.$1,
                        item.$2,
                        () => item.$3(anchor),
                        flat: true,
                      ),
                    ),
              ],
            ),
          ),
        );
        return Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (choosing) ...[PageModes(r, dismiss), gap(6)],
            FittedBox(fit: BoxFit.scaleDown, child: pill),
          ],
        );
      },
    );
  }
}
