import 'dart:math' as math;

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

class CouchBump extends StatefulWidget {
  const CouchBump(this.on, {required this.child, super.key});
  final bool on;
  final Widget child;

  static final _bell = _Bell();

  static void ring(LogicalKeyboardKey key) => _bell.ring(switch (key) {
    LogicalKeyboardKey.arrowLeft => const Offset(-1, 0),
    LogicalKeyboardKey.arrowRight => const Offset(1, 0),
    LogicalKeyboardKey.arrowUp => const Offset(0, -1),
    _ => const Offset(0, 1),
  });

  @override
  State<CouchBump> createState() => _CouchBumpState();
}

class _Bell extends ChangeNotifier {
  Offset way = Offset.zero;

  void ring(Offset next) {
    way = next;
    notifyListeners();
  }
}

class _CouchBumpState extends State<CouchBump>
    with SingleTickerProviderStateMixin {
  AnimationController? _move;
  Offset _way = Offset.zero;

  static const _far = 11.0;

  @override
  void initState() {
    super.initState();
    CouchBump._bell.addListener(_rung);
  }

  @override
  void dispose() {
    CouchBump._bell.removeListener(_rung);
    _move?.dispose();
    super.dispose();
  }

  void _rung() {
    if (!widget.on || !mounted || MediaQuery.disableAnimationsOf(context)) {
      return;
    }
    final fresh = _move == null;
    final move = _move ??= AnimationController(
      vsync: this,
      duration: const Duration(milliseconds: 230),
    );
    if (move.isAnimating) return;
    _way = CouchBump._bell.way;
    if (fresh) setState(() {});
    move.forward(from: 0);
  }

  @override
  Widget build(BuildContext context) {
    final move = _move;
    return AnimatedBuilder(
      animation: move ?? kAlwaysDismissedAnimation,
      builder: (context, child) => Transform.translate(
        offset: move == null || !move.isAnimating
            ? Offset.zero
            : _way * (_far * math.sin(move.value * math.pi)),
        child: child,
      ),
      child: widget.child,
    );
  }
}
