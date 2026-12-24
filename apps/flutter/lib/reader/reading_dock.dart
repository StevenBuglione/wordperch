import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'music/dock.dart';
import 'music/reading_music.dart';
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
  final whole = GlobalKey();

  void choose(bool open) {
    choosing = open;
    widget.reader.openOver.show(
      this,
      open: open && !displayOf(context).couch,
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
  Widget build(BuildContext context) =>
      MusicButton.slot(widget.reader.music, _dock);

  Widget _dock(BuildContext context, ReadingMusic? music) {
    final r = widget.reader, w = context.words, tones = Tones.of(context);
    final active = r.listening
        ? w.settingsListen
        : r.focus
        ? w.settingsFocus
        : w.settingsPage;
    final items = <(String, IconData, ValueChanged<BuildContext>)>[
      (w.readerContents, Icons.list, (_) => widget.contents()),
      if (widget.xray case final xray?)
        (w.settingsXray, Icons.center_focus_strong, (_) => xray()),
      if (widget.ask case final ask?)
        (w.readerAsk, Icons.chat_bubble_outline_rounded, (_) => ask()),
      if (widget.talk case final talk?)
        (w.readerTalk, Icons.graphic_eq, (_) => talk()),
      if (widget.display case final display?)
        (w.settingsDisplay, Icons.text_fields, display),
    ];
    void dismiss() {
      setState(() => choose(false));
      widget.close?.call();
    }

    final d = displayOf(context);
    void toggle() {
      if (!choosing && r.focus) {
        r.stopVoice?.call();
        r.pause();
      }
      setState(() => choose(!choosing));
      if (choosing) widget.choosing?.call();
    }

    if ((d.short || d.panelLayout) && r.focus && !r.listening && choosing) {
      return TapRegion(
        onTapOutside: (_) => toggle(),
        child: PageModes(r, dismiss),
      );
    }
    if (d.mobile && !d.short && !r.listening) {
      return TapRegion(
        groupId: r,
        onTapOutside: choosing ? (_) => toggle() : null,
        child: PhoneReadingDock(
          key: whole,
          music: music == null ? null : MusicButton(music, around: whole),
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
        final wide = !d.narrow && box.maxWidth >= 540;
        final height = d.panelLayout ? 48.0 : 44.0;
        final labels =
            !d.panelLayout || MediaQuery.textScalerOf(context).scale(17) < 22;
        final roomy =
            d.panelLayout &&
            box.maxWidth >= 670 &&
            MediaQuery.textScalerOf(context).scale(1) <= 1.1;
        final pill = GlassSurface(
          child: Padding(
            padding: EdgeInsets.symmetric(
              horizontal: roomy
                  ? 14
                  : wide
                  ? 12
                  : 5,
              vertical: 5,
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              spacing: roomy
                  ? 17
                  : wide
                  ? 10
                  : widget.display != null && box.maxWidth >= 350
                  ? 7
                  : 2,
              children: [
                Press(
                  w.clientReadingMode,
                  (d.short || d.panelLayout) && r.focus && !r.listening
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
                        text(active, roomy ? 17 : 15, bold: true, lines: 1),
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
                  if (wide &&
                      labels &&
                      (item.$1 == w.settingsXray ||
                          widget.display != null &&
                              box.maxWidth >= 670 &&
                              (item.$1 == w.readerContents ||
                                  item.$1 == w.readerAsk ||
                                  item.$1 == w.readerTalk)))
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
                            text(
                              item.$1,
                              roomy ? 17 : 15,
                              weight: roomy ? FontWeight.w500 : FontWeight.w600,
                            ),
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
                        size: height,
                      ),
                    ),
                if (music != null && d.mobile) MusicButton(music, side: height),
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
