import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';

import 'leaves.dart';

class LeafMark extends StatefulWidget {
  const LeafMark({
    required this.colors,
    required this.size,
    this.pose = const LeafPose(fan: .55, turning: 1, glow: 0, ink: 1.5),
    this.count = 7,
    super.key,
  });
  final LeafColors colors;
  final LeafPose pose;
  final Size size;
  final int count;

  @override
  State<LeafMark> createState() => _LeafMarkState();
}

class _LeafMarkState extends State<LeafMark>
    with SingleTickerProviderStateMixin {
  final time = ValueNotifier<double>(.8);
  late final Ticker ticker = createTicker(
    (now) => time.value = .8 + now.inMicroseconds / 1e6,
  );

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final still = MediaQuery.disableAnimationsOf(context);
    if (still && ticker.isActive) ticker.stop();
    if (!still && !ticker.isActive) ticker.start();
  }

  @override
  void dispose() {
    ticker.dispose();
    time.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => RepaintBoundary(
    child: CustomPaint(size: widget.size, painter: _MarkPainter(this)),
  );
}

class _MarkPainter extends CustomPainter {
  _MarkPainter(this.state) : super(repaint: state.time);
  final _LeafMarkState state;

  @override
  void paint(Canvas canvas, Size size) => Leaves(
    pose: state.widget.pose,
    colors: state.widget.colors,
    time: state.time.value,
    count: state.widget.count,
    depth: .5,
  ).paint(canvas, size);

  @override
  bool shouldRepaint(_MarkPainter old) => true;
}
