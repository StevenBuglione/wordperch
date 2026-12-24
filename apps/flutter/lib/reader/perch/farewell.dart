import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';

import 'art.dart';
import 'director.dart';
import 'pace.dart';
import 'scene.dart';

class PerchFarewell extends StatelessWidget {
  const PerchFarewell(this.director, {super.key});
  final PerchDirector director;
  @override
  Widget build(BuildContext context) => IgnorePointer(
    child: ExcludeSemantics(
      child: ValueListenableBuilder(
        valueListenable: director.farewell,
        builder: (context, last, _) => last == null
            ? const SizedBox.shrink()
            : _Leaving(director, last, key: ObjectKey(last)),
      ),
    ),
  );
}

class _Leaving extends StatefulWidget {
  const _Leaving(this.director, this.last, {super.key});
  final PerchDirector director;
  final Farewell last;
  @override
  State<_Leaving> createState() => _LeavingState();
}

class _LeavingState extends State<_Leaving>
    with SingleTickerProviderStateMixin {
  static const _lasts = 1.35, _longestStep = 1 / 30;
  final clock = ValueNotifier(0.0);
  late final Ticker ticker;
  var _before = Duration.zero;

  @override
  void initState() {
    super.initState();
    ticker = createTicker(_advance);
    unawaited(ticker.start());
  }

  void _advance(Duration elapsed) {
    final passed = (elapsed - _before).inMicroseconds / 1e6;
    _before = elapsed;
    clock.value = math.min(
      _lasts,
      clock.value + math.min(passed, _longestStep),
    );
    if (clock.value < _lasts) return;
    ticker.stop();
    WidgetsBinding.instance.addPostFrameCallback(
      (_) => widget.director.bowed(),
    );
  }

  @override
  void dispose() {
    ticker.dispose();
    clock.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => CustomPaint(
    size: Size.infinite,
    painter: _LeavingPainter(widget.director, widget.last, clock),
  );
}

class _LeavingPainter extends CustomPainter {
  _LeavingPainter(this.director, this.last, this.clock) : super(repaint: clock);
  final PerchDirector director;
  final Farewell last;
  final ValueListenable<double> clock;

  @override
  void paint(Canvas canvas, Size size) {
    final gone = clock.value;
    final stage = director.stage(dark: last.dark);
    final ground = 1 - smooth(seg(gone, .1, .55));
    canvas
      ..save()
      ..clipRect(Offset.zero & size);
    if (ground > 0) {
      canvas.drawColor(
        stage.palette.ground.withValues(alpha: ground),
        BlendMode.srcOver,
      );
    }
    canvas
      ..save()
      ..translate(last.art.left, last.art.top);
    PerchSetting(last.art.size, last.top).place(canvas);
    stage.paintFarewell(canvas, last.clock, gone);
    canvas.restore();
    final words = 1 - smooth(seg(gone, 0, .3));
    if (last.picture case final picture? when words > 0) {
      canvas.drawImageRect(
        picture,
        Offset.zero & Size(picture.width.toDouble(), picture.height.toDouble()),
        last.page,
        Paint()..color = Color.fromRGBO(0, 0, 0, words),
      );
    }
    canvas.restore();
  }

  @override
  bool shouldRepaint(_LeavingPainter old) => old.last != last;
}
