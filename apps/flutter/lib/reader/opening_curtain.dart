import 'dart:async';

import 'package:flutter/widgets.dart';

import '../data/page_opening.dart';
import 'page_arrival.dart';
import 'warm_up.dart';

class OpeningCurtain extends StatefulWidget {
  const OpeningCurtain(
    this.opening, {
    required this.handOver,
    required this.child,
    this.steps = warmUpSteps,
    super.key,
  });
  final PageOpening opening;
  final VoidCallback handOver;
  final List<WarmStep> steps;
  final Widget child;

  static const longest = Duration(seconds: 2);
  static const stepLimit = Duration(milliseconds: 250);
  static const allSteps = Duration(milliseconds: 700);
  static const afterArrival = Duration(milliseconds: 100);
  static const settles = 2;

  @override
  State<OpeningCurtain> createState() => _OpeningCurtainState();
}

class _OpeningCurtainState extends State<OpeningCurtain> {
  final _arrived = Completer<void>();
  Widget? _sample;
  int _turn = 0;
  Duration? _arrivedAt;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) => unawaited(_raise()));
  }

  Future<void> _raise() async {
    final spent = Stopwatch()..start();
    final OpeningCurtain(:opening, :handOver) = widget;
    try {
      await _warm(spent);
      await _clear();
      final left = OpeningCurtain.longest - spent.elapsed;
      if (!left.isNegative) {
        await _arrived.future.timeout(left, onTimeout: () {});
      }
    } finally {
      await _clear();
      handOver();
      await opening.finish();
    }
  }

  Future<void> _clear() async {
    _turn++;
    if (!mounted || _sample == null) return;
    setState(() => _sample = null);
    for (var frame = 0; frame < OpeningCurtain.settles; frame++) {
      await WidgetsBinding.instance.endOfFrame;
    }
  }

  bool _spent(Duration elapsed) {
    if (elapsed > OpeningCurtain.allSteps) return true;
    if (!_arrived.isCompleted) return false;
    final arrivedAt = _arrivedAt ??= elapsed;
    return elapsed - arrivedAt > OpeningCurtain.afterArrival;
  }

  Future<void> _warm(Stopwatch spent) async {
    for (final step in widget.steps) {
      if (!mounted || _spent(spent.elapsed)) return;
      if (!widget.opening.tries(step.name)) continue;
      final began = spent.elapsedMilliseconds;
      try {
        await _draw(step).timeout(OpeningCurtain.stepLimit);
      } on Object catch (error) {
        debugPrint('Getting ${step.name} ready was skipped. $error');
      }
      if (!mounted) return;
      widget.opening.warmed(step.name, spent.elapsedMilliseconds - began);
    }
  }

  Future<void> _draw(WarmStep step) async {
    final turn = ++_turn;
    await step.prepare?.call();
    for (var frame = 1; frame <= step.frames; frame++) {
      if (!mounted || turn != _turn) return;
      final along = frame / step.frames;
      setState(() => _sample = step.draw(context, along));
      await WidgetsBinding.instance.endOfFrame;
    }
  }

  @override
  Widget build(BuildContext context) => NotificationListener<PageArrived>(
    onNotification: (_) {
      if (!_arrived.isCompleted) _arrived.complete();
      return true;
    },
    child: Stack(
      fit: StackFit.expand,
      children: [
        widget.child,
        if (_sample case final sample?)
          IgnorePointer(
            child: ExcludeSemantics(
              child: ExcludeFocus(
                child: Overlay.wrap(
                  child: TickerMode(enabled: false, child: sample),
                ),
              ),
            ),
          ),
      ],
    ),
  );
}
