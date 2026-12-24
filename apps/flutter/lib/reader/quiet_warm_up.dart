import 'dart:async';

import 'package:flutter/gestures.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../data/page_opening.dart';
import 'page_arrival.dart';
import 'warm_up.dart';

class QuietWarmUp extends StatefulWidget {
  const QuietWarmUp(
    this.opening, {
    required this.child,
    this.steps = warmUpSteps,
    super.key,
  });
  final PageOpening opening;
  final List<WarmStep> steps;
  final Widget child;

  static const firstRest = Duration(milliseconds: 800);
  static const afterTouch = Duration(seconds: 3);
  static const between = Duration(milliseconds: 120);
  static const stepLimit = Duration(milliseconds: 250);

  @override
  State<QuietWarmUp> createState() => _QuietWarmUpState();
}

class _QuietWarmUpState extends State<QuietWarmUp> {
  late final List<WarmStep> _left = [
    if (!widget.opening.plain) ...widget.steps,
  ];
  Widget? _sample;
  Timer? _rest;
  int _turn = 0;
  bool _begun = false;

  @override
  void initState() {
    super.initState();
    GestureBinding.instance.pointerRouter.addGlobalRoute(_pointer);
    HardwareKeyboard.instance.addHandler(_key);
  }

  void _pointer(PointerEvent event) {
    if (event is PointerRemovedEvent || event is PointerAddedEvent) return;
    _touched();
  }

  bool _key(KeyEvent event) {
    _touched();
    return false;
  }

  void _touched() {
    if (_rest == null) return;
    _turn++;
    if (_sample != null) setState(() => _sample = null);
    _after(QuietWarmUp.afterTouch);
  }

  void _after(Duration wait) {
    _rest?.cancel();
    _rest = _left.isEmpty || !mounted
        ? null
        : Timer(wait, () => unawaited(_next()));
  }

  bool _arrived(PageArrived page) {
    if (page.library && !_begun) {
      _begun = true;
      unawaited(widget.opening.gone.then((_) => _after(QuietWarmUp.firstRest)));
    }
    return false;
  }

  bool get _moving => SchedulerBinding.instance.transientCallbackCount > 0;

  Future<void> _next() async {
    if (!mounted) return;
    if (_moving) return _after(QuietWarmUp.between);
    final step = _left.first, turn = ++_turn;
    final spent = Stopwatch()..start();
    var done = true;
    try {
      done = await _draw(step, turn).timeout(QuietWarmUp.stepLimit);
    } on Object catch (error) {
      debugPrint('Getting ${step.name} ready was skipped. $error');
    }
    if (!mounted || turn != _turn) return;
    _turn++;
    if (done) _left.remove(step);
    widget.opening.warmed(step.name, spent.elapsedMilliseconds);
    setState(() => _sample = null);
    _after(QuietWarmUp.between);
  }

  Future<bool> _draw(WarmStep step, int turn) async {
    final sample = step.sample;
    if (sample == null) return step.ready!();
    for (var frame = 1; frame <= step.frames; frame++) {
      if (!mounted || turn != _turn) return false;
      setState(() => _sample = sample(context, frame / step.frames));
      await WidgetsBinding.instance.endOfFrame;
    }
    return true;
  }

  @override
  void dispose() {
    _rest?.cancel();
    GestureBinding.instance.pointerRouter.removeGlobalRoute(_pointer);
    HardwareKeyboard.instance.removeHandler(_key);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Stack(
    fit: StackFit.expand,
    children: [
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
      NotificationListener<PageArrived>(
        key: const ValueKey('page'),
        onNotification: _arrived,
        child: widget.child,
      ),
    ],
  );
}
