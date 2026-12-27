import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import '../../domain/thinking.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'words.dart';

class ThinkingLine extends StatefulWidget {
  const ThinkingLine(
    this.thinking, {
    required this.open,
    required this.toggle,
    this.instead,
    this.size = 17,
    this.announces = true,
    super.key,
  });
  final Thinking thinking;
  final bool open;
  final VoidCallback toggle;
  final String? instead;
  final double size;
  final bool announces;

  static int linesAt(BuildContext context, double size, {TextScaler? scaler}) =>
      (scaler ?? MediaQuery.textScalerOf(context)).scale(size) > size * 1.4
      ? 2
      : 1;

  static double tallAt(
    BuildContext context,
    double size, {
    TextScaler? scaler,
  }) => math.max(
    44,
    (scaler ?? MediaQuery.textScalerOf(context)).scale(size) *
            1.28 *
            linesAt(context, size, scaler: scaler) +
        14,
  );

  @override
  State<ThinkingLine> createState() => _ThinkingLineState();
}

class _ThinkingLineState extends State<ThinkingLine> {
  final pace = ThinkingPace();
  Timer? _next;
  bool _watched = false;
  String? _ending;

  void _toggle() {
    _ending = null;
    widget.toggle();
  }

  @override
  void dispose() {
    _next?.cancel();
    super.dispose();
  }

  ThinkingItem _waiting() {
    final now =
        SchedulerBinding.instance.currentSystemFrameTimeStamp.inMilliseconds;
    final item = pace.at(widget.thinking, now);
    _next?.cancel();
    if (pace.wait(now) case final left?) {
      _next = Timer(Duration(milliseconds: left + 10), () {
        if (mounted) setState(() {});
      });
    }
    return item;
  }

  @override
  Widget build(BuildContext context) {
    final ThinkingLine(:thinking, :open, :size, :instead) = widget;
    final copy = context.words;
    final lines = ThinkingLine.linesAt(context, size);
    final item = thinking.working ? _waiting() : ThinkingPace.nothing;
    if (!thinking.working) _next?.cancel();
    final opens = !thinking.empty;
    final shut = !open || !opens;
    final words = thinking.working
        ? instead ?? (shut ? copy.waiting(item) : copy.composerThinking)
        : lines == 1
        ? copy.settled(thinking)
        : copy.settled(thinking).replaceFirst(' · ', '\n');
    final spoken = thinking.working
        ? instead ?? copy.waitingAloud(item)
        : copy.settled(thinking, aloud: true);
    if (thinking.working) {
      _ending = null;
    } else if (_watched) {
      _ending = spoken;
    }
    _watched = thinking.working;
    final hint = switch ((shut, thinking.thought)) {
      (true, true) => copy.thinkingShow,
      (false, true) => copy.thinkingHide,
      (true, false) => copy.thinkingShowSteps,
      (false, false) => copy.thinkingHideSteps,
    };
    final line = SizedBox(
      height: ThinkingLine.tallAt(context, size),
      width: double.infinity,
      child: Breathing(
        thinking.working,
        _changing(
          context,
          _Words(
            words,
            size,
            lines: lines,
            open: opens ? open : null,
            key: ValueKey((words, opens)),
          ),
        ),
      ),
    );
    return Semantics(
      container: true,
      liveRegion: widget.announces && (thinking.working || spoken == _ending),
      expanded: opens ? open : null,
      label: opens ? null : spoken,
      excludeSemantics: !opens,
      child: opens
          ? Press(
              '$spoken. $hint',
              _toggle,
              line,
              grow: false,
              pointerFeedback: false,
              radius: 10,
            )
          : line,
    );
  }

  Widget _changing(BuildContext context, Widget words) {
    final still = MediaQuery.disableAnimationsOf(context);
    return AnimatedSwitcher(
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
      child: words,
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
  final bool? open;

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
      shown =
          '${words.substring(0, cut).replaceFirst(RegExp(r'[,. ·]+$'), '')}…';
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
        if (open case final open?) ...[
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
