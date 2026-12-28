import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../domain/read_share.dart';
import '../kit.dart';
import 'chapter_reading.dart';
import 'components.dart';
import 'display_options.dart';
import 'focus/chapter_clock.dart';
import 'i18n/language.dart';
import 'reading_session.dart';

String pageProgressLabel(
  BuildContext context,
  ReadingSession r, {
  double? preview,
}) {
  final percent = readPercent(preview ?? r.chapterShare);
  final left = r.remaining.chapter;
  return left == null || preview != null
      ? context.words.readerChapterShare(percent)
      : context.words.readerChapterBriefMinutesLeft(percent, left);
}

class PageTimeline extends StatefulWidget {
  const PageTimeline(
    this.reader, {
    this.open,
    this.foreground = Colors.white,
    this.toggleInfo,
    this.hideInfo,
    this.onPreview,
    required this.showLabel,
    this.docked = false,
    super.key,
  });
  final ReadingSession reader;
  final VoidCallback? open, toggleInfo, hideInfo;
  final ValueChanged<double?>? onPreview;
  final bool showLabel, docked;
  final Color foreground;
  @override
  State<PageTimeline> createState() => _PageTimeline();
}

class _PageTimeline extends State<PageTimeline> {
  double? preview;
  void commit(double fraction) {
    unawaited(widget.reader.goToShare(fraction.clamp(0, 1)).onError((_, _) {}));
    widget.onPreview?.call(null);
    setState(() {
      preview = null;
      widget.hideInfo?.call();
    });
  }

  @override
  Widget build(BuildContext context) {
    final r = widget.reader, words = context.words;
    final quiet = widget.open != null;
    final d = displayOf(context);
    final ink = quiet ? pageInk(context, r) : widget.foreground;
    final fraction = preview ?? r.chapterShare;
    final percent = readPercent(fraction);
    final clock = r.focus && d.mobile;
    final label = clock
        ? chapterClock(words, r, preview: preview)
        : pageProgressLabel(context, r, preview: preview);
    final original = r.focus ? d.mobile : d.readerChrome && r.prefs.line == 0;
    final track = LinearProgressIndicator(
      semanticsLabel: words.clientChapterProgress,
      semanticsValue: '$percent',
      value: fraction,
      minHeight: quiet || r.focus
          ? 3
          : original
          ? 4
          : 5,
      backgroundColor: ink.withValues(
        alpha: original
            ? .28
            : r.focus
            ? .24
            : .16,
      ),
      color: original ? ink : r.prefs.lineColor,
      borderRadius: BorderRadius.circular(5),
    );
    if (quiet) {
      return Stack(
        alignment: Alignment.center,
        children: [
          IgnorePointer(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                gap(21),
                Semantics(container: true, child: track),
                if (widget.showLabel) ...[
                  gap(6),
                  Align(
                    alignment: Alignment.centerRight,
                    child: text(label, 13, color: ink.withValues(alpha: .75)),
                  ),
                ],
                gap(20),
              ],
            ),
          ),
          Positioned.fill(
            child: Press(
              words.clientReadingMode,
              widget.open!,
              const SizedBox.expand(),
            ),
          ),
        ],
      );
    }
    final showLabel = widget.showLabel;
    final slider = LayoutBuilder(
      builder: (context, box) {
        void move(double x) => setState(() {
          preview = (x / box.maxWidth).clamp(0.0, 1.0);
          widget.onPreview?.call(preview);
          widget.hideInfo?.call();
        });
        return Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (clock && showLabel)
              gap(1.4 * (MediaQuery.textScalerOf(context).scale(13) - 13)),
            Semantics(
              container: true,
              slider: true,
              value: clock && showLabel
                  ? label
                  : context.words.readerChapterShare(percent),
              increasedValue: context.words.readerChapterShare(
                (percent + 5).clamp(0, 100),
              ),
              decreasedValue: context.words.readerChapterShare(
                (percent - 5).clamp(0, 100),
              ),
              label: r.focus
                  ? words.readerGesturesReadingPosition
                  : words.clientChapterProgress,
              onIncrease: () => commit(fraction + .05),
              onDecrease: () => commit(fraction - .05),
              onTap: widget.toggleInfo,
              child: ExcludeSemantics(
                child: Listener(
                  onPointerCancel: (_) {
                    if (preview != null) {
                      widget.onPreview?.call(null);
                      setState(() => preview = null);
                    }
                  },
                  child: GestureDetector(
                    behavior: HitTestBehavior.opaque,
                    onTap: widget.toggleInfo,
                    onHorizontalDragStart: (s) => move(s.localPosition.dx),
                    onHorizontalDragUpdate: (e) => move(e.localPosition.dx),
                    onHorizontalDragEnd: (_) {
                      if (preview != null) commit(preview!);
                    },
                    onHorizontalDragCancel: () {
                      widget.onPreview?.call(null);
                      setState(() => preview = null);
                    },
                    child: SizedBox(
                      height: widget.docked ? 44 : 48,
                      child: Stack(
                        alignment: Alignment.center,
                        clipBehavior: Clip.none,
                        children: [
                          track,
                          if (preview != null)
                            Positioned(
                              left: (box.maxWidth - 12) * fraction,
                              child: Container(
                                width: 12,
                                height: 12,
                                decoration: BoxDecoration(
                                  shape: BoxShape.circle,
                                  color: ink,
                                ),
                              ),
                            ),
                          if (!widget.docked && (preview != null || showLabel))
                            Positioned(
                              right: 0,
                              left: clock ? 0 : null,
                              bottom: clock ? 30 : null,
                              top: clock ? null : -4,
                              child: clock
                                  ? Align(
                                      alignment: Alignment.centerRight,
                                      child: ChapterClock(label, ink),
                                    )
                                  : text(label, 13, color: ink),
                            ),
                        ],
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ],
        );
      },
    );
    if (!widget.docked) return slider;
    final resting = showLabel
        ? pageProgressLabel(context, r)
        : context.words.readerPercent(100);
    Widget figure(String value) => Text(
      value,
      maxLines: 1,
      textAlign: TextAlign.end,
      style: type(
        13,
        weight: FontWeight.w500,
        color: ink,
      ).copyWith(fontFeatures: const [FontFeature.tabularFigures()]),
    );
    return LayoutBuilder(
      builder: (context, box) => Row(
        children: [
          Expanded(child: slider),
          gap(12),
          ConstrainedBox(
            constraints: BoxConstraints(maxWidth: box.maxWidth * .56),
            child: ExcludeSemantics(
              child: FittedBox(
                fit: BoxFit.scaleDown,
                child: Stack(
                  alignment: AlignmentDirectional.centerEnd,
                  children: [
                    Visibility.maintain(visible: false, child: figure(resting)),
                    figure(
                      showLabel || preview != null
                          ? label
                          : context.words.readerChapterShare(percent),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}
