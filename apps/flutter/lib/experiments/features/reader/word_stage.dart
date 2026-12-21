import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import 'reading_controller.dart';

class WordStage extends StatefulWidget {
  const WordStage(this.d, this.reader, {super.key});
  final Display d;
  final ReadingController reader;
  @override
  State<WordStage> createState() => _WordStageState();
}

class _WordStageState extends State<WordStage> {
  double drag = 0;
  int origin = 0;
  @override
  Widget build(BuildContext context) {
    final r = widget.reader, d = widget.d;
    final active = context.select<ReadingController, bool>((c) => c.active);
    return Semantics(
      button: true,
      label: active ? 'Pause' : 'Play from word',
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: r.toggle,
        onHorizontalDragStart: (_) {
          drag = 0;
          origin = r.word;
        },
        onHorizontalDragUpdate: (e) {
          drag += e.delta.dx;
          r.seek(origin - (drag / 18).round());
        },
        onVerticalDragStart: (_) {
          drag = 0;
          origin = r.wpm;
        },
        onVerticalDragUpdate: (e) {
          drag += e.delta.dy;
          r.pace(origin - (drag / 28).round() * 25);
        },
        child: ColoredBox(
          color: active ? Colors.black : Colors.transparent,
          child: Align(
            alignment: Alignment.topCenter,
            child: FractionallySizedBox(
              heightFactor: d.short
                  ? .52
                  : d.h <= 640
                  ? .62
                  : .69,
              child: Center(
                child: ConstrainedBox(
                  constraints: BoxConstraints(maxWidth: d.couch ? 1300 : 780),
                  child: PivotWord(
                    d,
                    context.select<ReadingController, String>((r) => r.current),
                    context.watch<ReaderPreferences>(),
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

class PivotWord extends StatelessWidget {
  const PivotWord(
    this.d,
    this.word,
    this.prefs, {
    super.key,
    this.serif = true,
  });
  final String word;
  final ReaderPreferences prefs;
  final bool serif;
  final Display d;
  @override
  Widget build(BuildContext context) {
    final letters = word.characters.toList();
    if (letters.isEmpty) return const SizedBox.shrink();
    final index = switch (letters.length) {
      <= 1 => 0,
      <= 5 => 1,
      <= 9 => 2,
      <= 13 => 3,
      _ => 4,
    };
    final prefix = letters.take(index).join(), pivot = letters[index];
    final style = type(
      (d.couch
              ? 108.0
              : d.short
              ? 46.0
              : d.split
              ? 76.0
              : 52.0) +
          prefs.font * 5,
      book: serif,
      weight: FontWeight.w500,
      height: 1.1,
    );
    final span = TextSpan(
      style: style,
      children: [
        TextSpan(text: prefix),
        TextSpan(
          text: pivot,
          style: TextStyle(color: prefs.pivotColor),
        ),
        TextSpan(text: letters.skip(index + 1).join()),
      ],
    );
    final scaler = MediaQuery.textScalerOf(context);
    final p = TextPainter(
      text: span,
      textDirection: TextDirection.ltr,
      textScaler: scaler,
    )..layout();
    final boxes = p.getBoxesForSelection(
      TextSelection(
        baseOffset: prefix.length,
        extentOffset: prefix.length + pivot.length,
      ),
    );
    final mid = boxes.isEmpty ? p.width / 2 : boxes.first.toRect().center.dx;
    final width = p.width;
    p.dispose();
    return LayoutBuilder(
      builder: (_, b) {
        final axis = b.maxWidth * (d.mobile && !d.short ? .39 : .5);
        final scale = math
            .min(
              1.0,
              math.min(
                (axis - 12) / math.max(1, mid),
                (b.maxWidth - axis - 12) / math.max(1, width - mid),
              ),
            )
            .clamp(.01, 1.0);
        return Padding(
          padding: EdgeInsets.only(
            left: (axis - mid * scale).clamp(0, b.maxWidth),
          ),
          child: Align(
            alignment: Alignment.centerLeft,
            child: SizedBox(
              width: width * scale,
              child: FittedBox(fit: BoxFit.scaleDown, child: Text.rich(span)),
            ),
          ),
        );
      },
    );
  }
}

class FocusTransport extends StatelessWidget {
  const FocusTransport(this.d, this.r, {super.key});
  final Display d;
  final ReadingController r;
  @override
  Widget build(BuildContext context) {
    final side = d.couch
        ? 78.0
        : d.short
        ? 44.0
        : d.split
        ? 58.0
        : 48.0;
    return Center(
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          circle(
            'Previous sentence',
            Icons.replay_rounded,
            () => r.sentence(-1),
            surface: controlSurface(d.split),
            size: side,
          ),
          gap(
            d.couch
                ? 42
                : d.split
                ? 30
                : 19,
          ),
          circle(
            'Play',
            Icons.play_arrow_rounded,
            r.toggle,
            size: d.couch
                ? 110
                : d.short
                ? 54
                : d.split
                ? 84
                : 70,
            surface: controlSurface(d.split),
            first: d.couch,
          ),
          gap(
            d.couch
                ? 42
                : d.split
                ? 30
                : 19,
          ),
          circle(
            'Next sentence',
            Icons.refresh_rounded,
            () => r.sentence(1),
            surface: controlSurface(d.split),
            size: side,
          ),
        ],
      ),
    );
  }
}

class ChapterLine extends StatelessWidget {
  const ChapterLine(this.d, {super.key});
  final Display d;
  @override
  Widget build(BuildContext context) => LinearProgressIndicator(
    semanticsLabel: 'Chapter progress',
    value: context.select<ReadingController, double>((r) => r.progress),
    color: context.select<ReaderPreferences, Color>((p) => p.lineColor),
    minHeight: d.couch ? 4 : 2,
    backgroundColor: Colors.white.withValues(alpha: .19),
    borderRadius: BorderRadius.circular(2),
    trackGap: 0,
    stopIndicatorRadius: 0,
  );
}
