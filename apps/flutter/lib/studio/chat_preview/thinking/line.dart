import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/wp_glyph.dart';
import 'trace.dart';

class ThoughtLine extends StatelessWidget {
  const ThoughtLine(
    this.trace, {
    required this.open,
    required this.toggle,
    this.size = 17,
    super.key,
  });
  final Trace trace;
  final bool open;
  final VoidCallback toggle;
  final double size;

  static int linesAt(BuildContext context, double size) =>
      MediaQuery.textScalerOf(context).scale(size) > size * 1.4 ? 2 : 1;

  static double tallAt(BuildContext context, double size) => math.max(
    44,
    MediaQuery.textScalerOf(context).scale(size) *
            1.28 *
            linesAt(context, size) +
        14,
  );

  @override
  Widget build(BuildContext context) {
    final lines = linesAt(context, size);
    final words = trace.working
        ? open
              ? 'Thinking'
              : trace.line.words
        : lines == 1
        ? trace.told()
        : trace.told().replaceFirst(' · ', '\n');
    final spoken = trace.working ? trace.line.spoken : trace.told(aloud: true);
    final still = MediaQuery.disableAnimationsOf(context);
    return Semantics(
      liveRegion: trace.working,
      expanded: open,
      child: Press(
        '$spoken. ${open ? 'Hide' : 'Show'} the thinking',
        toggle,
        SizedBox(
          height: tallAt(context, size),
          width: double.infinity,
          child: Breathing(
            trace.working,
            AnimatedSwitcher(
              duration: motion(context, 460),
              switchInCurve: const Interval(.3, 1, curve: Curves.easeOut),
              switchOutCurve: const Interval(.45, 1, curve: Curves.easeIn),
              layoutBuilder: (now, before) => Stack(
                alignment: AlignmentDirectional.centerStart,
                children: [...before, ?now],
              ),
              transitionBuilder: (child, shown) => AnimatedBuilder(
                animation: shown,
                child: child,
                builder: (context, child) => Opacity(
                  opacity: shown.value,
                  child: Transform.translate(
                    offset: still
                        ? Offset.zero
                        : Offset(
                            0,
                            shown.status == AnimationStatus.reverse
                                ? -5 * (1 - shown.value)
                                : 7 * (1 - shown.value),
                          ),
                    child: child,
                  ),
                ),
              ),
              child: _Words(
                words,
                size,
                lines: lines,
                open: open,
                key: ValueKey(words),
              ),
            ),
          ),
        ),
        grow: false,
        pointerFeedback: false,
        radius: 10,
      ),
    );
  }
}

class _Words extends StatelessWidget {
  const _Words(
    this.words,
    this.size, {
    required this.lines,
    required this.open,
    super.key,
  });
  final String words;
  final double size;
  final int lines;
  final bool open;

  String _fitted(TextStyle style, TextScaler scaler, double wide) {
    final painter = TextPainter(
      textDirection: TextDirection.ltr,
      textScaler: scaler,
      maxLines: lines,
    );
    bool fits(String line) {
      painter
        ..text = TextSpan(text: line, style: style)
        ..layout(maxWidth: wide);
      return !painter.didExceedMaxLines;
    }

    var shown = words;
    while (!fits(shown)) {
      final cut = words.lastIndexOf(' ', math.max(0, shown.length - 2));
      if (cut <= 0) break;
      shown = '${words.substring(0, cut).replaceFirst(RegExp(r'[,.]$'), '')}…';
    }
    painter.dispose();
    return shown;
  }

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final scaler = MediaQuery.textScalerOf(context);
    final style = type(
      size,
      color: tone.secondary,
      tracking: -.15,
      height: 1.28,
      optical: tone == Tones.phoneDark,
      weight: MediaQuery.boldTextOf(context) ? FontWeight.w600 : null,
    );
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        Flexible(
          child: LayoutBuilder(
            builder: (context, box) => Text(
              _fitted(style, scaler, box.maxWidth),
              style: style,
              maxLines: lines,
              overflow: TextOverflow.ellipsis,
              textWidthBasis: TextWidthBasis.longestLine,
            ),
          ),
        ),
        gap(5),
        AnimatedRotation(
          turns: open ? .25 : 0,
          duration: motion(context, 300),
          curve: curve,
          child: WpGlyph(
            Icons.chevron_right,
            size: scaler.scale(size).clamp(size, size * 1.6) * .82,
            color: tone.secondary.withValues(alpha: .8),
          ),
        ),
      ],
    );
  }
}

class Breathing extends StatefulWidget {
  const Breathing(this.on, this.child, {super.key});
  final bool on;
  final Widget child;

  @override
  State<Breathing> createState() => _BreathingState();
}

class _BreathingState extends State<Breathing>
    with SingleTickerProviderStateMixin {
  late final breath = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1500),
  );
  late final depth = CurvedAnimation(parent: breath, curve: Curves.easeInOut);

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _settle();
  }

  @override
  void didUpdateWidget(Breathing old) {
    super.didUpdateWidget(old);
    if (old.on != widget.on) _settle();
  }

  void _settle() {
    if (widget.on && !MediaQuery.disableAnimationsOf(context)) {
      if (!breath.isAnimating) unawaited(breath.repeat(reverse: true));
    } else if (breath.value > 0) {
      unawaited(breath.animateBack(0, duration: motion(context, 300)));
    }
  }

  @override
  void dispose() {
    depth.dispose();
    breath.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => FadeTransition(
    opacity: Tween<double>(begin: 1, end: .72).animate(depth),
    child: widget.child,
  );
}
