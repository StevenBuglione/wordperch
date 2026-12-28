import 'dart:math' as math;

import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import '../../domain/figures.dart';
import '../../domain/growth.dart';
import 'count_painter.dart';
import 'dial.dart';
import 'edge_words.dart';
import 'look.dart';

typedef CountDial = ({
  String id,
  String label,
  double value,
  double min,
  double max,
  double step,
  double per,
});

class CountPicture extends StatefulWidget {
  const CountPicture({
    required this.one,
    required this.many,
    required this.start,
    required this.every,
    required this.unit,
    required this.time,
    required this.end,
    required this.kept,
    required this.hidden,
    this.line,
    this.control,
    this.moved,
    super.key,
  });
  final String one, many, unit;
  final String? line;
  final double start, every, time, end;
  final double? kept;
  final bool hidden;
  final CountDial? control;
  final ValueChanged<double>? moved;

  @override
  State<CountPicture> createState() => _CountPictureState();
}

class _CountPictureState extends State<CountPicture>
    with TickerProviderStateMixin {
  late final Ticker ticker = createTicker(_tick);
  late final turn = AnimationController(
    vsync: this,
    duration: const Duration(minutes: 4),
  );
  Duration last = Duration.zero;
  late double each = widget.control?.value ?? 2;
  double time = 0, pace = 0;
  double kept = 0, veil = 0;
  bool holding = false, fresh = true;

  double get wanted => math.log((widget.kept ?? 1).clamp(1e-12, 1.0));

  Growth get growth => Growth(
    start: widget.start,
    each: each,
    every: widget.every,
    per: widget.control?.per ?? 1,
  );

  @override
  void initState() {
    super.initState();
    time = 0;
    veil = widget.hidden ? 1 : 0;
    pace = widget.time;
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (fresh && StageScope.of(context).settled) {
      time = widget.time;
      kept = wanted;
    }
    fresh = false;
    if (!StageScope.of(context).still && !turn.isAnimating) {
      turn.repeat().ignore();
    }
    _wake();
  }

  @override
  void didUpdateWidget(CountPicture old) {
    super.didUpdateWidget(old);
    if (old.time != widget.time) pace = (widget.time - time).abs();
    _wake();
  }

  @override
  void dispose() {
    ticker.dispose();
    turn.dispose();
    super.dispose();
  }

  void _wake() {
    if (StageScope.of(context).still) {
      time = widget.time;
      each = holding ? each : widget.control?.value ?? each;
      kept = wanted;
      veil = widget.hidden ? 1 : 0;
      return;
    }
    if (ticker.isActive) return;
    last = Duration.zero;
    ticker.start().ignore();
  }

  void _tick(Duration now) {
    final seconds = ((now - last).inMicroseconds / 1e6).clamp(0.0, .05);
    last = now;
    double near(double from, double to, double speed) {
      final next = from + (to - from) * (1 - math.exp(-seconds * speed));
      return (to - next).abs() < .0015 * math.max(1, to.abs()) ? to : next;
    }

    final asked = widget.control?.value ?? each;
    if (!holding) each = near(each, asked, 7);
    final left = widget.time - time;
    final step = math.max(pace, 1) / 5.4 * seconds;
    time = left.abs() <= step ? widget.time : time + left.sign * step;
    final fall = 5.2 * seconds;
    final arrived = time == widget.time || wanted > kept;
    kept = !arrived
        ? kept
        : (wanted - kept).abs() <= fall
        ? wanted
        : kept + (wanted - kept).sign * fall;
    veil = near(veil, widget.hidden ? 1 : 0, 5);
    setState(() {});
    if (!holding &&
        time == widget.time &&
        each == asked &&
        kept == wanted &&
        veil == (widget.hidden ? 1 : 0)) {
      ticker.stop();
    }
  }

  @override
  Widget build(BuildContext context) =>
      LayoutBuilder(builder: (context, box) => _drawn(context, box.maxHeight));

  Widget _drawn(BuildContext context, double stage) {
    final scope = StageScope.of(context);
    final look = scope.look;
    final count = growth.after(time);
    final left = count * math.exp(kept);
    String say(double count) => figuresIn(
      Localizations.localeOf(context).languageCode,
      spoken(count, million: scope.copy.million, billion: scope.copy.billion),
    );
    final fewer = kept < -.001;
    final number = say(left);
    final unit = crowdUnit(left);
    final control = widget.control;
    return MediaQuery.withClampedTextScaling(
      maxScaleFactor: StageLook.largest,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (widget.line case final line?) ...[
            KeptLine(line, stage: stage),
            const SizedBox(height: 18),
          ],
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: StageLook.margin),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 3,
              children: [
                Opacity(
                  opacity: 1 - veil,
                  child: FittedBox(
                    fit: BoxFit.scaleDown,
                    child: Text(
                      number,
                      maxLines: 1,
                      style: look.title().copyWith(
                        fontSize: 64,
                        letterSpacing: -2.8,
                        height: 1.04,
                        fontFeatures: const [FontFeature.tabularFigures()],
                      ),
                    ),
                  ),
                ),
                Text(
                  fewer
                      ? scope.copy.leftOf(say(count), widget.many)
                      : scope.copy.after(
                          number == '1' ? widget.one : widget.many,
                          '${time.round()}',
                          widget.unit,
                        ),
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                  style: look.detail(),
                ),
              ],
            ),
          ),
          const SizedBox(height: 14),
          Expanded(
            child: RepaintBoundary(
              child: CustomPaint(
                size: Size.infinite,
                painter: CountPainter(
                  growth: growth,
                  count: count,
                  left: left,
                  veil: veil,
                  look: look,
                  turn: turn,
                ),
              ),
            ),
          ),
          AnimatedOpacity(
            opacity: scope.hearing ? 0 : 1,
            duration: Duration(milliseconds: scope.still ? 0 : 240),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Padding(
                  padding: const EdgeInsets.fromLTRB(
                    StageLook.margin,
                    10,
                    StageLook.margin,
                    0,
                  ),
                  child: AnimatedSwitcher(
                    duration: scope.still
                        ? Duration.zero
                        : const Duration(milliseconds: 320),
                    switchInCurve: const Interval(.5, 1),
                    switchOutCurve: const Interval(.5, 1),
                    layoutBuilder: (now, before) => Stack(
                      alignment: Alignment.centerLeft,
                      children: [...before, ?now],
                    ),
                    child: Text(
                      unit > 1
                          ? scope.copy.manyPoint(say(unit), widget.many)
                          : scope.copy.onePoint(widget.one),
                      key: ValueKey(unit),
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                      style: look.small(),
                    ),
                  ),
                ),
                if (control != null && !scope.asking)
                  Padding(
                    padding: const EdgeInsets.symmetric(
                      horizontal: StageLook.margin,
                    ),
                    child: StageDial(
                      label: control.label,
                      value: each,
                      min: control.min,
                      max: control.max,
                      step: control.step,
                      held: (value) {
                        holding = true;
                        each = value;
                        _wake();
                        if (scope.still) setState(() {});
                      },
                      left: (value) {
                        holding = false;
                        widget.moved?.call(value);
                        scope.touch(
                          control.id,
                          value,
                          scope.copy.setTo(
                            control.label,
                            StageDial.written(context, value),
                          ),
                        );
                      },
                    ),
                  ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
