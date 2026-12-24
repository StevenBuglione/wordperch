import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';

import 'director.dart';
import 'scene.dart';
import 'shapes.dart';
import 'stage.dart';

class PerchSetting {
  const PerchSetting(this.size, this.top);
  final Size size;
  final double top;

  static const nameBelowBook = 40.0;

  double get scale => math.min(
    (size.width / frameWidth).clamp(.85, 1.15),
    math.max(.3, (size.height - top - 8) / 230),
  );
  double get book => size.height - math.max(20, nameBelowBook * scale);

  void place(Canvas canvas) => canvas
    ..translate(size.width / 2, book)
    ..scale(scale)
    ..translate(-perchX, -perchY);
}

class PerchArt extends StatefulWidget {
  const PerchArt(
    this.director, {
    required this.dark,
    required this.label,
    required this.top,
    super.key,
  });
  final PerchDirector director;
  final bool dark;
  final String label;
  final double top;
  @override
  State<PerchArt> createState() => _PerchArtState();
}

class _PerchArtState extends State<PerchArt> {
  static const _restBetween = Duration(milliseconds: 25);
  late final AppLifecycleListener lifecycle;
  Timer? _rest;
  int? _frame;
  Duration? _last;
  bool _watched = true, _foreground = true;

  PerchDirector get director => widget.director;
  bool get _running =>
      _watched && _foreground && !director.still && !director.waiting;

  @override
  void initState() {
    super.initState();
    lifecycle = AppLifecycleListener(
      onStateChange: (state) {
        _foreground =
            state == AppLifecycleState.resumed ||
            state == AppLifecycleState.inactive;
        _schedule();
      },
    );
    director.addListener(_schedule);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _watched = TickerMode.valuesOf(context).enabled;
    _schedule();
  }

  @override
  void didUpdateWidget(PerchArt old) {
    super.didUpdateWidget(old);
    if (old.director != director) {
      old.director.removeListener(_schedule);
      director.addListener(_schedule);
      _schedule();
    }
  }

  @override
  void dispose() {
    director.removeListener(_schedule);
    lifecycle.dispose();
    _stop();
    super.dispose();
  }

  void _stop() {
    _rest?.cancel();
    _rest = null;
    if (_frame case final frame?) {
      SchedulerBinding.instance.cancelFrameCallbackWithId(frame);
    }
    _frame = null;
    _last = null;
  }

  void _schedule() {
    if (!_running) return _stop();
    if (_frame != null) return;
    if (director.busy) {
      _rest?.cancel();
      _rest = null;
      _ask();
    } else {
      _rest ??= Timer(_restBetween, () {
        _rest = null;
        if (_running && _frame == null) _ask();
      });
    }
  }

  void _ask() =>
      _frame = SchedulerBinding.instance.scheduleFrameCallback((now) {
        _frame = null;
        final last = _last;
        _last = now;
        if (last == null) {
          _schedule();
        } else {
          director.advance((now - last).inMicroseconds / 1e6);
        }
      });

  @override
  Widget build(BuildContext context) => Semantics(
    image: true,
    label: widget.label,
    child: RepaintBoundary(
      child: CustomPaint(
        painter: _PerchPainter(
          director,
          director.stage(dark: widget.dark),
          widget.top,
        ),
        willChange: true,
      ),
    ),
  );
}

class _PerchPainter extends CustomPainter {
  _PerchPainter(this.director, this.stage, this.top) : super(repaint: director);
  final PerchDirector director;
  final Stage stage;
  final double top;

  @override
  void paint(Canvas canvas, Size size) {
    canvas.save();
    PerchSetting(size, top).place(canvas);
    stage.paintMoment(canvas, PerchMoment.of(director));
    canvas.restore();
  }

  @override
  bool shouldRepaint(_PerchPainter old) =>
      old.director != director || old.stage != stage || old.top != top;
}
