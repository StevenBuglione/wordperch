import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../domain/thinking.dart';
import '../../kit.dart';
import 'line.dart';
import 'trail.dart';

const _size = 19.0, _largest = 1.6;

class SpokenThinkingLine extends StatelessWidget {
  const SpokenThinkingLine(
    this.thinking, {
    required this.open,
    required this.toggle,
    super.key,
  });
  final Thinking thinking;
  final bool open;
  final VoidCallback toggle;

  static double tallAt(BuildContext context) => ThinkingLine.tallAt(
    context,
    _size,
    scaler: MediaQuery.textScalerOf(context).clamp(maxScaleFactor: _largest),
  );

  @override
  Widget build(BuildContext context) => TweenAnimationBuilder<double>(
    tween: Tween(begin: 0, end: 1),
    duration: motion(context, 840),
    curve: const Interval(.48, 1, curve: Curves.easeOut),
    builder: (context, shown, line) => Opacity(opacity: shown, child: line),
    child: MediaQuery.withClampedTextScaling(
      maxScaleFactor: _largest,
      child: ThinkingLine(
        thinking,
        open: open,
        toggle: toggle,
        size: _size,
        announces: false,
      ),
    ),
  );
}

class SpokenThinkingTrail extends StatefulWidget {
  const SpokenThinkingTrail(
    this.thinking, {
    required this.close,
    this.chapter,
    super.key,
  });
  final Thinking thinking;
  final VoidCallback close;
  final int? chapter;
  static const fade = 24.0;

  @override
  State<SpokenThinkingTrail> createState() => _SpokenThinkingTrailState();
}

class _SpokenThinkingTrailState extends State<SpokenThinkingTrail> {
  final scroll = _TrailPlace();

  @override
  void dispose() {
    scroll.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => MediaQuery.withClampedTextScaling(
    maxScaleFactor: _largest,
    child: TweenAnimationBuilder<double>(
      tween: Tween(begin: 0, end: 1),
      duration: motion(context, 460),
      curve: const Interval(.3, 1, curve: Curves.easeOut),
      builder: (context, shown, trail) => Opacity(opacity: shown, child: trail),
      child: ShaderMask(
        blendMode: BlendMode.dstIn,
        shaderCallback: (box) => LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          stops: [
            0,
            SpokenThinkingTrail.fade /
                math.max(SpokenThinkingTrail.fade, box.height),
          ],
          colors: const [Color(0x00000000), Color(0xff000000)],
        ).createShader(box),
        child: LayoutBuilder(builder: _list),
      ),
    ),
  );

  Widget _list(BuildContext context, BoxConstraints box) => ScrollConfiguration(
    behavior: ScrollConfiguration.of(context).copyWith(scrollbars: false),
    child: SingleChildScrollView(
      controller: scroll,
      reverse: true,
      padding: const EdgeInsets.only(top: SpokenThinkingTrail.fade),
      child: ConstrainedBox(
        constraints: BoxConstraints(
          minHeight: math.max(0, box.maxHeight - SpokenThinkingTrail.fade),
        ),
        child: Align(
          alignment: Alignment.topCenter,
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            excludeFromSemantics: true,
            onTap: widget.close,
            child: ThinkingTrail(
              widget.thinking,
              chapter: widget.chapter,
              size: _size,
            ),
          ),
        ),
      ),
    ),
  );
}

class _TrailPlace extends ScrollController {
  @override
  ScrollPosition createScrollPosition(
    ScrollPhysics physics,
    ScrollContext context,
    ScrollPosition? oldPosition,
  ) => _TrailPosition(
    physics: physics,
    context: context,
    oldPosition: oldPosition,
  );
}

class _TrailPosition extends ScrollPositionWithSingleContext {
  _TrailPosition({
    required super.physics,
    required super.context,
    super.oldPosition,
  });

  @override
  bool applyContentDimensions(double minScrollExtent, double maxScrollExtent) {
    if (hasContentDimensions && hasPixels && pixels > 8) {
      final grown = maxScrollExtent - this.maxScrollExtent;
      if (grown > 0) {
        correctPixels(pixels + grown);
        super.applyContentDimensions(minScrollExtent, maxScrollExtent);
        return false;
      }
    }
    return super.applyContentDimensions(minScrollExtent, maxScrollExtent);
  }
}
