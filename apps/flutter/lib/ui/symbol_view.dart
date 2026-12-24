import 'package:material_ui/material_ui.dart';

import 'motion.dart';
import 'symbol_pen.dart';
import 'symbol_pose.dart';
import 'tones.dart';
import 'wp_symbol.dart';

export 'wp_symbol.dart' show SymbolWeight, WpSymbol;

class SymbolView extends StatefulWidget {
  const SymbolView(
    this.symbol, {
    this.size = 24,
    this.color,
    this.weight = SymbolWeight.regular,
    this.label,
    super.key,
  });
  final WpSymbol symbol;
  final double size;
  final Color? color;
  final SymbolWeight weight;
  final String? label;

  @override
  State<SymbolView> createState() => _SymbolViewState();
}

class _SymbolViewState extends State<SymbolView>
    with SingleTickerProviderStateMixin {
  late final _turn = AnimationController.unbounded(vsync: this, value: 1);
  late WpSymbol _from = widget.symbol;
  SymbolPose? _start;

  @override
  void didUpdateWidget(SymbolView old) {
    super.didUpdateWidget(old);
    if (old.symbol == widget.symbol) return;
    final before = SymbolPose.of(old.symbol);
    _start = _start != null && before != null && _start!.reaches(before)
        ? _start!.toward(before, _turn.value)
        : before;
    _from = old.symbol;
    _turn.value = 0;
    if (MediaQuery.disableAnimationsOf(context)) {
      _start = null;
      _turn.animateTo(1, duration: crossfade);
    } else {
      _turn.spring(1, UiSpring.slide, still: false, speed: 0);
    }
  }

  @override
  void dispose() {
    _turn.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => _SymbolFrame(
    label: widget.label,
    size: widget.size,
    painter: SymbolPainter(
      from: _from,
      to: widget.symbol,
      start: _start,
      progress: _turn,
      color: _ink(context, widget.color),
      weight: widget.weight,
      grow: !MediaQuery.disableAnimationsOf(context),
    ),
  );
}

class SymbolMorph extends StatelessWidget {
  const SymbolMorph(
    this.from,
    this.to,
    this.progress, {
    this.size = 24,
    this.color,
    this.weight = SymbolWeight.regular,
    super.key,
  });
  final WpSymbol from, to;
  final Animation<double> progress;
  final double size;
  final Color? color;
  final SymbolWeight weight;

  @override
  Widget build(BuildContext context) => _SymbolFrame(
    size: size,
    painter: SymbolPainter(
      from: from,
      to: to,
      start: SymbolPose.of(from),
      progress: progress,
      color: _ink(context, color),
      weight: weight,
      grow: true,
    ),
  );
}

Color _ink(BuildContext context, Color? color) => color == null
    ? IconTheme.of(context).color ?? Tones.of(context).ink
    : Tones.paint(context, color);

class _SymbolFrame extends StatelessWidget {
  const _SymbolFrame({required this.size, required this.painter, this.label});
  final double size;
  final CustomPainter painter;
  final String? label;

  @override
  Widget build(BuildContext context) => Semantics(
    label: label,
    child: Center(
      widthFactor: 1,
      heightFactor: 1,
      child: CustomPaint(size: Size.square(size), painter: painter),
    ),
  );
}

class SymbolPainter extends CustomPainter {
  SymbolPainter({
    required this.from,
    required this.to,
    required this.progress,
    required this.color,
    required this.weight,
    required this.grow,
    this.start,
  }) : super(repaint: progress);
  final WpSymbol from, to;
  final SymbolPose? start;
  final Animation<double> progress;
  final Color color;
  final SymbolWeight weight;
  final bool grow;

  @override
  void paint(Canvas canvas, Size size) {
    final t = progress.value;
    if (from == to || (t - 1).abs() < .0005) {
      to.paint(canvas, size, color, weight: weight);
      return;
    }
    final before = start, after = SymbolPose.of(to);
    if (before != null && after != null && before.reaches(after)) {
      paintSymbol(
        canvas,
        size,
        color,
        before.toward(after, t).parts(),
        weight.stroke(size.width),
      );
      return;
    }
    final shown = t.clamp(0.0, 1.0);
    _faded(canvas, size, from, 1 - shown / .6);
    _faded(canvas, size, to, (shown - .4) / .6);
  }

  void _faded(Canvas canvas, Size size, WpSymbol symbol, double shown) {
    if (shown <= 0) return;
    final scale = grow ? .7 + shown * .3 : 1.0;
    canvas
      ..save()
      ..translate(size.width / 2 * (1 - scale), size.height / 2 * (1 - scale))
      ..scale(scale);
    symbol.paint(
      canvas,
      size,
      color.withValues(alpha: color.a * shown),
      weight: weight,
    );
    canvas.restore();
  }

  @override
  bool shouldRepaint(SymbolPainter old) =>
      old.from != from ||
      old.to != to ||
      old.start != start ||
      old.color != color ||
      old.weight != weight ||
      old.progress != progress;
}
