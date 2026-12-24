import 'package:material_ui/material_ui.dart';

import '../../domain/catch_up.dart';
import '../../domain/chapter_end_words.dart';
import '../../domain/kept_lines.dart';
import '../haptics.dart';
import '../motion.dart';
import '../press.dart';
import '../story/bits.dart';
import '../tokens.dart';
import '../typography.dart';
import 'quiet_choice.dart';

class KeptLines extends StatefulWidget {
  const KeptLines(
    this.lines, {
    required this.ink,
    required this.go,
    required this.answered,
    this.words = const ChapterEndWords(),
    super.key,
  });
  final List<KeptLine> lines;
  final Color ink;
  final ValueChanged<BookLine> go;
  final void Function(KeptLine line, {required bool known}) answered;
  final ChapterEndWords words;

  @override
  State<KeptLines> createState() => _KeptLinesState();
}

class _KeptLinesState extends State<KeptLines> {
  int at = 0;
  bool open = false;

  void _answer({required bool known}) {
    widget.answered(widget.lines[at], known: known);
    setState(() {
      at++;
      open = false;
    });
  }

  void _show() {
    Haptics.selection();
    setState(() => open = true);
  }

  @override
  Widget build(BuildContext context) => Arrive(
    child: at < widget.lines.length
        ? KeyedSubtree(key: ValueKey(at), child: _line(widget.lines[at].line))
        : const SizedBox(width: double.infinity),
  );

  Widget _choices(List<Widget> choices, {required bool shown}) => IgnorePointer(
    ignoring: !shown,
    child: ExcludeSemantics(
      excluding: !shown,
      child: AnimatedOpacity(
        opacity: shown ? 1 : 0,
        duration: motion(context, 200),
        child: Wrap(spacing: 8, runSpacing: 8, children: choices),
      ),
    ),
  );

  Widget _line(BookLine line) {
    final ink = widget.ink, words = widget.words;
    final small = type(
      14,
      weight: FontWeight.w500,
      color: ink.withValues(alpha: .62),
      tracking: -.1,
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(words.marked, style: small),
        const SizedBox(height: 6),
        _Covered(
          line.words,
          open: open,
          ink: ink,
          label: open
              ? '${line.words} ${words.chapter(line.chapter)}'
              : words.covered(line.words.substring(0, coverFrom(line.words))),
          tap: open ? () => widget.go(line) : _show,
        ),
        const SizedBox(height: 10),
        Stack(
          children: [
            _choices(shown: !open, [
              QuietChoice(words.uncover, _show, ink: ink),
            ]),
            _choices(shown: open, [
              QuietChoice(words.known, () => _answer(known: true), ink: ink),
              QuietChoice(words.again, () => _answer(known: false), ink: ink),
            ]),
          ],
        ),
      ],
    );
  }
}

class _Covered extends StatelessWidget {
  const _Covered(
    this.words, {
    required this.open,
    required this.ink,
    required this.label,
    required this.tap,
  });
  final String words, label;
  final bool open;
  final Color ink;
  final VoidCallback tap;

  @override
  Widget build(BuildContext context) {
    final from = coverFrom(words);
    final style = type(
      20,
      book: true,
      optical: true,
      color: ink.withValues(alpha: .92),
      height: 1.42,
    );
    return Press(
      label,
      tap,
      radius: UiCorner.cell,
      grow: false,
      Padding(
        padding: const EdgeInsets.symmetric(vertical: 4),
        child: TweenAnimationBuilder<double>(
          tween: Tween(end: open ? 1 : 0),
          duration: motion(context, 420),
          curve: curve,
          builder: (context, shown, _) => CustomPaint(
            painter: _Bars(
              words: words,
              from: from,
              style: style,
              scaler: MediaQuery.textScalerOf(context),
              direction: Directionality.of(context),
              color: ink.withValues(alpha: .13 * (1 - shown)),
            ),
            child: Text.rich(
              TextSpan(
                style: style,
                children: [
                  TextSpan(text: words.substring(0, from)),
                  TextSpan(
                    text: words.substring(from),
                    style: TextStyle(color: ink.withValues(alpha: .92 * shown)),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _Bars extends CustomPainter {
  _Bars({
    required this.words,
    required this.from,
    required this.style,
    required this.scaler,
    required this.direction,
    required this.color,
  });
  final String words;
  final int from;
  final TextStyle style;
  final TextScaler scaler;
  final TextDirection direction;
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    if (color.a == 0) return;
    final text = TextPainter(
      text: TextSpan(text: words, style: style),
      textDirection: direction,
      textScaler: scaler,
    )..layout(maxWidth: size.width);
    final rows = <double, Rect>{};
    for (final box in text.getBoxesForSelection(
      TextSelection(baseOffset: from, extentOffset: words.length),
    )) {
      final rect = box.toRect();
      rows[rect.top] = rows[rect.top]?.expandToInclude(rect) ?? rect;
    }
    text.dispose();
    for (final row in rows.values) {
      canvas.drawRRect(
        RRect.fromRectAndRadius(
          Rect.fromLTRB(row.left, row.top + 4, row.right, row.bottom - 3),
          const Radius.circular(6),
        ),
        Paint()..color = color,
      );
    }
  }

  @override
  bool shouldRepaint(_Bars old) =>
      old.color != color || old.words != words || old.scaler != scaler;
}
