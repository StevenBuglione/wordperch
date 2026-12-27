import 'dart:async';

import 'package:flutter/foundation.dart' show listEquals;
import 'package:flutter/gestures.dart' show PointerDeviceKind;
import 'package:material_ui/material_ui.dart';

import '../data/reading_settings.dart';
import '../domain/curl_shape.dart';
import '../domain/turn_motion.dart';
import '../ui/hand_speed.dart';
import '../ui/haptics.dart';
import '../ui/motion.dart';
import 'page_curl.dart';

typedef TurnSheet = ({Object id, Widget child});

class PageTurner extends StatefulWidget {
  const PageTurner({
    required this.here,
    required this.beside,
    required this.more,
    required this.commit,
    required this.style,
    required this.paper,
    required this.enabled,
    this.mirrored = false,
    this.started,
    this.moved,
    super.key,
  });
  final TurnSheet here;
  final TurnSheet? Function({required bool next}) beside;
  final bool Function({required bool next}) more;
  final Future<void> Function({required bool next, TurnSheet? to}) commit;
  final PageTurn style;
  final Color paper;
  final bool enabled, mirrored;
  final VoidCallback? started;
  final ValueChanged<PageTurn>? moved;

  @override
  State<PageTurner> createState() => PageTurnerState();
}

class PageTurnerState extends State<PageTurner> with TickerProviderStateMixin {
  late final _at = AnimationController.unbounded(vsync: this);
  late final _dissolve = AnimationController(
    vsync: this,
    duration: crossfade,
    value: 1,
  );
  TurnSheet? _next, _back, _left;
  Timer? _calmer;
  bool _skipping = false;
  bool _calm = true, _held = false, _asked = false;
  int _toward = 0;
  double _caught = 0, _grip = .72, _width = 1;

  bool get _still => MediaQuery.disableAnimationsOf(context);
  PageTurn get _style => _still ? PageTurn.fade : widget.style;
  double get _sign => widget.mirrored ? 1 : -1;
  double get position => _at.value;

  @override
  void initState() {
    super.initState();
    if (widget.style == PageTurn.curl) PageCurl.paper.prepare();
    _dissolve.addListener(_moved);
    _at
      ..addListener(_moved)
      ..addListener(_cross)
      ..addStatusListener(_rested);
  }

  @override
  void didUpdateWidget(PageTurner oldWidget) {
    super.didUpdateWidget(oldWidget);
    final old = oldWidget;
    if (widget.style == PageTurn.curl) PageCurl.paper.prepare();
    if (old.here.id == widget.here.id) return;
    if (_skipping) return _skipped();
    final speed = _at.isAnimating ? _at.velocity : 0.0, at = _at.value;
    if (widget.here.id == _next?.id) {
      _arrive(old.here, at - 1, speed, next: true);
    } else if (widget.here.id == _back?.id) {
      _arrive(old.here, at + 1, speed, next: false);
    } else {
      _left = old.here;
      _next = _back = null;
      _at.value = 0;
      _calm = true;
      _dissolve.value = 0;
      unawaited(_dissolve.forward().whenComplete(_forget));
    }
    _asked = false;
    _toward = 0;
  }

  void _arrive(TurnSheet from, double at, double speed, {required bool next}) {
    _back = next ? from : null;
    _next = next ? null : from;
    _calm = false;
    _at.value = at.clamp(-1.0, 1.0);
    if (_held) {
      _caught = _at.value;
    } else {
      _spring(0, speed);
    }
  }

  void _moved() => widget.moved?.call(_style);

  void _forget() {
    if (mounted) setState(() => _left = null);
  }

  void _spring(double to, [double speed = 0]) => _at.spring(
    to,
    UiSpring.turn,
    still: _still && _at.value == to,
    speed: speed,
  );

  void _rested(AnimationStatus status) {
    if (status != AnimationStatus.completed || _held || _asked) return;
    if (_at.value.abs() > .001 || _calm) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && !_at.isAnimating && !_held) setState(() => _calm = true);
    });
  }

  int skip() {
    final pending = _toward;
    _calmer?.cancel();
    _held = _asked = _calm = false;
    _skipping = true;
    _toward = 0;
    _at.value = 0;
    return pending;
  }

  void _skipped() {
    _skipping = false;
    _next = _back = _left = null;
    _calmer = Timer(const Duration(milliseconds: 200), () {
      if (!_held && !_at.isAnimating) setState(() => _calm = true);
    });
  }

  void _go(int to, [double speed = 0]) {
    _asked = true;
    _toward = to;
    if ((to > 0 ? _next : _back) != null) _spring(to.toDouble(), speed);
    _cross();
  }

  void _cross() {
    if (_toward == 0 || _at.value * _toward < 0) return;
    final next = _toward > 0;
    _toward = 0;
    unawaited(_commit(next: next));
  }

  Future<void> _commit({required bool next}) async {
    final id = widget.here.id;
    await widget.commit(next: next, to: next ? _next : _back);
    await WidgetsBinding.instance.endOfFrame;
    if (!mounted || widget.here.id != id) return;
    _asked = false;
    _spring(0);
  }

  void _need() {
    if (_next == null || _at.value <= 0) _next = widget.beside(next: true);
    if (_back == null || _at.value >= 0) _back = widget.beside(next: false);
  }

  double _reach(double at) => _style != PageTurn.curl
      ? _width
      : _width * CurlShape.full * (at >= 0 ? 2 : 1);

  void _down(DragDownDetails details) {
    if (_asked) return;
    _held = true;
    _skipping = false;
    _caught = _at.value;
    _at.stop();
  }

  void _start(DragStartDetails details) {
    if (!_held) return;
    final height = context.size?.height ?? 1;
    if (_at.value.abs() < .02) {
      _grip = (details.localPosition.dy / height).clamp(0.0, 1.0);
    }
    setState(_need);
    widget.started?.call();
  }

  void _drag(DragUpdateDetails details) {
    if (!_held) return;
    final by = (details.primaryDelta ?? 0) * _sign;
    _at.value = TurnMotion.follow(
      _at.value,
      by / _reach(_at.value + by.sign * .0001),
      ahead: _next != null,
      behind: _back != null,
    );
  }

  void _release(DragEndDetails details) {
    if (!_held) return;
    _held = false;
    final speed = (details.primaryVelocity ?? 0) * _sign, at = _at.value;
    final reach = _reach(at);
    final target = TurnMotion.settle(
      at,
      pull: at * reach / _width,
      speed: speed,
      caught: _caught,
      ahead: widget.more(next: true),
      behind: widget.more(next: false),
    );
    if (target == 0) {
      if (at != 0 && !widget.more(next: at > 0)) Haptics.limit();
      _spring(0, speed / reach);
    } else {
      _go(target, speed / reach);
    }
  }

  void _cancel() {
    if (!_held) return;
    _held = false;
    _spring(0);
  }

  @override
  void dispose() {
    _calmer?.cancel();
    _at.dispose();
    _dissolve.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    if (_calm) {
      _next = widget.beside(next: true);
      _back = widget.beside(next: false);
    }
    return LayoutBuilder(
      builder: (context, box) {
        _width = box.maxWidth;
        final back = _back, next = _next, left = _left;
        return Stack(
          fit: StackFit.expand,
          children: [
            if (next != null) _sheet(next, 1),
            _sheet(widget.here, 0),
            if (back != null) _sheet(back, -1),
            if (left != null)
              FadeTransition(
                key: ValueKey(('left', left.id)),
                opacity: ReverseAnimation(_dissolve),
                child: _inert(
                  ColoredBox(color: widget.paper, child: left.child),
                ),
              ),
            if (widget.enabled)
              HandDetector(
                key: const ValueKey('turn'),
                excludeFromSemantics: true,
                supportedDevices: const {PointerDeviceKind.touch},
                behavior: HitTestBehavior.translucent,
                onHorizontalDragDown: _down,
                onHorizontalDragStart: _start,
                onHorizontalDragUpdate: _drag,
                onHorizontalDragEnd: _release,
                onHorizontalDragCancel: _cancel,
              ),
          ],
        );
      },
    );
  }

  Widget _inert(Widget child) => ExcludeSemantics(
    child: ExcludeFocus(child: IgnorePointer(child: child)),
  );

  Widget _sheet(TurnSheet sheet, int role) => _Sheet(
    key: ValueKey(sheet.id),
    motion: _at,
    role: role,
    style: _style,
    grip: () => _grip,
    paper: widget.paper,
    mirrored: widget.mirrored,
    child: sheet.child,
  );
}

class _Sheet extends StatefulWidget {
  const _Sheet({
    required this.motion,
    required this.role,
    required this.style,
    required this.grip,
    required this.paper,
    required this.mirrored,
    required this.child,
    super.key,
  });
  final AnimationController motion;
  final int role;
  final PageTurn style;
  final ValueGetter<double> grip;
  final Color paper;
  final bool mirrored;
  final Widget child;

  @override
  State<_Sheet> createState() => _SheetState();
}

class _SheetState extends State<_Sheet> {
  final _copy = SnapshotController();
  late final _curl = PageCurl(widget.motion);

  @override
  void didUpdateWidget(_Sheet old) {
    super.didUpdateWidget(old);
    if (!listEquals([old.child, old.paper], [widget.child, widget.paper])) {
      _copy.clear();
    }
  }

  @override
  void dispose() {
    _copy.dispose();
    _curl.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => AnimatedBuilder(
    animation: widget.motion,
    child: SnapshotWidget(
      controller: _copy,
      painter: _curl,
      child: RepaintBoundary(
        child: ColoredBox(color: widget.paper, child: widget.child),
      ),
    ),
    builder: (context, child) {
      final at = widget.motion.value, role = widget.role;
      final moving = at.abs() > .0005;
      final shown =
          role == 0 || role > 0 && at > .0005 || role < 0 && at < -.0005;
      final curls = widget.style == PageTurn.curl && moving;
      final turned = curls
          ? switch (role) {
              0 when at > 0 => at,
              < 0 => 1 + at,
              _ => 0.0,
            }
          : 0.0;
      _curl
        ..turn = turned.clamp(0.0, 1.0) * CurlShape.full
        ..grip = widget.grip()
        ..mirrored = widget.mirrored
        ..back = _underside(widget.paper);
      _copy.allowSnapshotting = shown && turned > 0;
      final slides = widget.style == PageTurn.slide ? role - at : 0.0;
      final fades = widget.style != PageTurn.fade
          ? 1.0
          : switch (role) {
              0 => 1 - at.abs() * 1.8,
              _ => at.abs() * 1.8 - .8,
            }.clamp(0.0, 1.0);
      final active = role == 0 && !moving;
      return Offstage(
        offstage: !shown,
        child: TickerMode(
          enabled: active,
          child: ExcludeSemantics(
            excluding: role != 0,
            child: ExcludeFocus(
              excluding: role != 0,
              child: IgnorePointer(
                ignoring: !active,
                child: FractionalTranslation(
                  translation: Offset(widget.mirrored ? -slides : slides, 0),
                  child: Opacity(opacity: fades, child: child),
                ),
              ),
            ),
          ),
        ),
      );
    },
  );

  static Color _underside(Color paper) => paper.computeLuminance() < .2
      ? Color.lerp(paper, Colors.white, .13)!
      : Color.lerp(paper, Colors.black, .035)!;
}
