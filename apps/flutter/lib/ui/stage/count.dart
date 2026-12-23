import 'dart:math' as math;

import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import '../../domain/growth.dart';
import 'copy.dart';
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
    with SingleTickerProviderStateMixin {
  late final Ticker ticker = createTicker(_tick);
  final field = PointField();
  Duration last = Duration.zero;
  late double each = widget.control?.value ?? 2;
  double time = 0, pace = 0;
  double kept = 1, veil = 0;
  bool holding = false;

  Growth get growth =>
      Growth(start: widget.start, each: each, every: widget.every);

  @override
  void initState() {
    super.initState();
    time = 0;
    veil = widget.hidden ? 1 : 0;
    pace = widget.time;
    field.set(growth.after(time));
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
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
    field.dispose();
    super.dispose();
  }

  void _wake() {
    if (StageScope.of(context).still) {
      time = widget.time;
      each = holding ? each : widget.control?.value ?? each;
      kept = widget.kept ?? 1;
      veil = widget.hidden ? 1 : 0;
      field
        ..set(growth.after(time), still: true)
        ..dress(kept, veil);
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

    final wanted = widget.control?.value ?? each;
    if (!holding) each = near(each, wanted, 7);
    final left = widget.time - time;
    final step = math.max(pace, 1) / 3.4 * seconds;
    time = left.abs() <= step ? widget.time : time + left.sign * step;
    kept = near(kept, widget.kept ?? 1, 2.6);
    veil = near(veil, widget.hidden ? 1 : 0, 5);
    field
      ..set(growth.after(time))
      ..dress(kept, veil);
    final busy = field.advance(seconds);
    setState(() {});
    if (!busy &&
        !holding &&
        time == widget.time &&
        each == wanted &&
        kept == (widget.kept ?? 1) &&
        veil == (widget.hidden ? 1 : 0)) {
      ticker.stop();
    }
  }

  @override
  Widget build(BuildContext context) {
    final scope = StageScope.of(context);
    final look = scope.look;
    final count = growth.after(time);
    final level = tally(count).level;
    final number = spoken(count);
    final size = switch (level) {
      1 => StageCopy.thousand,
      2 => StageCopy.million,
      3 => StageCopy.billion,
      _ => null,
    };
    final control = widget.control;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (widget.line case final line?) ...[
          KeptLine(line),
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
                      fontSize: 56,
                      letterSpacing: -2.4,
                      height: 1.04,
                      fontFeatures: const [FontFeature.tabularFigures()],
                    ),
                  ),
                ),
              ),
              Text(
                '${number == '1' ? widget.one : widget.many} after ${time.round()} ${widget.unit}',
                style: look.detail(),
              ),
            ],
          ),
        ),
        Expanded(
          child: RepaintBoundary(
            child: CustomPaint(
              painter: CountPainter(field, look),
              child: Align(
                alignment: Alignment.bottomLeft,
                child: Padding(
                  padding: const EdgeInsets.fromLTRB(
                    StageLook.margin,
                    0,
                    StageLook.margin,
                    8,
                  ),
                  child: AnimatedSwitcher(
                    duration: scope.still ? Duration.zero : StageLook.arriving,
                    child: Text(
                      size == null || widget.hidden
                          ? ''
                          : StageCopy.eachPoint(size, widget.many),
                      key: ValueKey(widget.hidden ? 0 : level),
                      style: look.small(),
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
        if (control != null)
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: StageLook.margin),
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
                  StageCopy.setTo(control.label, StageDial.written(value)),
                );
              },
            ),
          ),
      ],
    );
  }
}
