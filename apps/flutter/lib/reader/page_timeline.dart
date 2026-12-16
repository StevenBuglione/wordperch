import 'package:flutter/material.dart';
import '../domain/text_anchor.dart';
import '../kit.dart';
import 'display_options.dart';
import 'i18n/language.dart';
import 'reading_session.dart';

/// The track always refers to this chapter. A tap on the expanded
/// track shows times. Only a drag (or an accessible adjustment) seeks.
class PageTimeline extends StatefulWidget {
  const PageTimeline(
    this.reader, {
    this.open,
    this.onPreview,
    required this.showLabel,
    super.key,
  });
  final ReadingSession reader;
  final VoidCallback? open;
  final ValueChanged<double?>? onPreview;
  final bool showLabel;
  @override
  State<PageTimeline> createState() => _PageTimeline();
}

class _PageTimeline extends State<PageTimeline> {
  double? preview;
  bool info = false;
  void commit(double fraction) {
    final r = widget.reader;
    var at = (fraction * r.text.length).round().clamp(0, r.text.length);
    if (!validOffsets(r.text, at, at) && at > 0) at--;
    r.seek(at);
    widget.onPreview?.call(null);
    setState(() {
      preview = null;
      info = false;
    });
  }

  @override
  Widget build(BuildContext context) {
    final r = widget.reader, words = context.words;
    final quiet = widget.open != null;
    final ink = quiet ? pageInk(r) : Colors.white;
    final fraction = preview ?? r.fraction;
    final percent = (fraction * 100).round();
    final left = r.remaining;
    final label = left.chapter == null || preview != null
        ? '$percent%'
        : words.readerChapterBriefMinutesLeft(percent, left.chapter);
    final track = LinearProgressIndicator(
      semanticsLabel: words.clientChapterProgress,
      semanticsValue: '$percent',
      value: fraction,
      minHeight: quiet || r.focus ? 3 : 5,
      backgroundColor: ink.withValues(alpha: r.focus ? .24 : .16),
      color: r.prefs.lineColor,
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
    return LayoutBuilder(
      builder: (context, box) {
        void move(double x) => setState(() {
          preview = (x / box.maxWidth).clamp(0.0, 1.0);
          widget.onPreview?.call(preview);
          info = false;
        });
        return Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (info && preview == null)
              Padding(
                padding: const EdgeInsets.only(top: 8),
                child: Wrap(
                  alignment: WrapAlignment.center,
                  spacing: 22,
                  runSpacing: 4,
                  children: [
                    Text(
                      left.chapter == null
                          ? words.readerChapterLine(percent)
                          : words.readerChapterLineMinutesLeft(
                              percent,
                              left.chapter,
                            ),
                    ),
                    if (left.book != null)
                      Text(words.readerDurationMinutes(left.book)),
                  ],
                ),
              ),
            Semantics(
              container: true,
              slider: true,
              value: '$percent%',
              increasedValue: '${(percent + 5).clamp(0, 100)}%',
              decreasedValue: '${(percent - 5).clamp(0, 100)}%',
              label: r.focus
                  ? words.readerGesturesReadingPosition
                  : words.clientChapterProgress,
              onIncrease: () => commit(fraction + .05),
              onDecrease: () => commit(fraction - .05),
              onTap: () => setState(() => info = !info),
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
                    onTap: () => setState(() => info = !info),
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
                      height: 48,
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
                                decoration: const BoxDecoration(
                                  shape: BoxShape.circle,
                                  color: Colors.white,
                                ),
                              ),
                            ),
                          if (preview != null || widget.showLabel)
                            Positioned(
                              right: 0,
                              top: -4,
                              child: text(label, 13, color: ink),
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
  }
}
