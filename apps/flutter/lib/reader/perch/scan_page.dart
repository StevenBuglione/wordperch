import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../native/code_scanner.dart';
import '../../ui/haptics.dart';
import '../../ui/press.dart';
import '../../ui/system_ink.dart';
import '../../ui/typography.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';

typedef ScanWords = String Function(ReaderStrings);

@immutable
class ScanReading {
  const ScanReading.refused(ScanWords this.refusal) : ask = null;
  const ScanReading.known(Future<ScanWords?> Function() this.ask)
    : refusal = null;
  final ScanWords? refusal;
  final Future<ScanWords?> Function()? ask;
}

enum ScanEnd { found, unanswered, typing }

Future<ScanEnd?> showPerchScan(
  BuildContext context, {
  required CodeScanner scanner,
  required ScanReading Function(String text) read,
}) {
  final still = MediaQuery.disableAnimationsOf(context);
  return Navigator.of(context).push(
    PageRouteBuilder<ScanEnd>(
      opaque: false,
      fullscreenDialog: true,
      transitionDuration: Duration(milliseconds: still ? 200 : 500),
      reverseTransitionDuration: Duration(milliseconds: still ? 200 : 420),
      pageBuilder: (_, _, _) => PerchScanPage(scanner: scanner, read: read),
      transitionsBuilder: (_, animation, _, child) => still
          ? FadeTransition(opacity: animation, child: child)
          : AnimatedBuilder(
              animation: animation,
              child: child,
              builder: (_, child) => ClipPath(
                clipper: _Iris(
                  const Cubic(.3, 0, .1, 1).transform(animation.value),
                ),
                child: child,
              ),
            ),
    ),
  );
}

class _Iris extends CustomClipper<Path> {
  const _Iris(this.open);
  final double open;

  @override
  Path getClip(Size size) {
    final centre = Offset(size.width / 2, size.height * 374 / 852);
    final reach = math.max(centre.dy, size.height - centre.dy);
    final whole = math.sqrt(centre.dx * centre.dx + reach * reach);
    return Path()
      ..addOval(Rect.fromCircle(center: centre, radius: whole * open));
  }

  @override
  bool shouldReclip(_Iris oldClipper) => oldClipper.open != open;
}

enum _Phase { starting, aiming, locked, refused, missing }

class PerchScanPage extends StatefulWidget {
  const PerchScanPage({required this.scanner, required this.read, super.key});
  final CodeScanner scanner;
  final ScanReading Function(String text) read;
  static const shortestLock = Duration(milliseconds: 900);
  @override
  State<PerchScanPage> createState() => _PerchScanPageState();
}

class _PerchScanPageState extends State<PerchScanPage> {
  late final AppLifecycleListener life;
  _Phase phase = _Phase.starting;
  ScanWords? notice, found;
  Rect? place;
  bool running = false, away = false, leaving = false;

  @override
  void initState() {
    super.initState();
    life = AppLifecycleListener(
      onHide: () {
        away = true;
        unawaited(_stop());
      },
      onResume: () {
        if (!away) return;
        away = false;
        if (phase != _Phase.locked) unawaited(_start());
      },
    );
    unawaited(_start());
  }

  @override
  void dispose() {
    life.dispose();
    unawaited(_stop());
    super.dispose();
  }

  Future<void> _start() async {
    if (running || leaving) return;
    running = true;
    final access = await widget.scanner.start(_seen);
    if (access != CameraAccess.ready) running = false;
    if (!mounted || leaving || away) return _stop();
    if (phase == _Phase.locked) return;
    setState(() {
      notice = null;
      phase = switch (access) {
        CameraAccess.ready => _Phase.aiming,
        CameraAccess.refused => _Phase.refused,
        CameraAccess.missing => _Phase.missing,
      };
    });
  }

  Future<void> _stop() async {
    if (!running) return;
    running = false;
    await widget.scanner.stop();
  }

  void _leave(ScanEnd? end) {
    if (leaving || !mounted) return;
    leaving = true;
    unawaited(_stop());
    Navigator.pop(context, end);
  }

  void _seen(SeenCode code) {
    if (!mounted || leaving || away || phase == _Phase.locked) return;
    final reading = widget.read(code.text);
    if (reading.ask case final ask?) {
      unawaited(_stop());
      Haptics.press();
      setState(() {
        phase = _Phase.locked;
        notice = null;
        place = code.place;
      });
      unawaited(_ask(ask));
    } else {
      setState(() => notice = reading.refusal);
    }
  }

  Future<void> _ask(Future<ScanWords?> Function() ask) async {
    final lock = Future<void>.delayed(PerchScanPage.shortestLock);
    final answer = await ask();
    if (!mounted || leaving) return;
    if (answer == null) return _leave(ScanEnd.unanswered);
    setState(() => found = answer);
    await lock;
    _leave(ScanEnd.found);
  }

  String _words(ReaderStrings w) => switch (phase) {
    _Phase.starting => w.perchScanAim,
    _Phase.aiming => notice?.call(w) ?? w.perchScanAim,
    _Phase.locked => found?.call(w) ?? w.perchScanChecking,
    _Phase.refused => w.perchScanRefused,
    _Phase.missing => w.perchScanMissing,
  };

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final locked = phase == _Phase.locked;
    final blocked = phase == _Phase.refused || phase == _Phase.missing;
    final pace = MediaQuery.disableAnimationsOf(context)
        ? Duration.zero
        : const Duration(milliseconds: 320);
    final words = Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        Flexible(
          child: SingleChildScrollView(
            child: Semantics(
              liveRegion: true,
              child: Text(
                _words(w),
                textAlign: TextAlign.center,
                style: type(
                  17,
                  weight: locked || notice != null
                      ? FontWeight.w600
                      : FontWeight.w400,
                  tracking: -.2,
                  height: 1.4,
                  color: Colors.white,
                ),
              ),
            ),
          ),
        ),
        const SizedBox(height: 22),
        if (blocked) ...[
          _Capsule(
            phase == _Phase.refused ? w.perchScanSettings : w.commonTryAgain,
            phase == _Phase.refused
                ? () => unawaited(widget.scanner.openSettings())
                : () => unawaited(_start()),
          ),
          const SizedBox(height: 10),
        ],
        _Capsule(w.perchScanTyped, () => _leave(ScanEnd.typing)),
      ],
    );
    return AnnotatedRegion<SystemUiOverlayStyle>(
      value: SystemInk.of(Brightness.light),
      child: Semantics(
        scopesRoute: true,
        namesRoute: true,
        explicitChildNodes: true,
        label: w.perchScan,
        child: Material(
          color: const Color(0xff0b0c0f),
          child: LayoutBuilder(
            builder: (context, room) {
              final view = room.biggest, safe = MediaQuery.paddingOf(context);
              final wide = view.width > view.height;
              final side = locked
                  ? 216.0
                  : math.min(264.0, view.shortestSide * (wide ? .6 : .68));
              final resting = Rect.fromCenter(
                center: wide
                    ? Offset(view.width * .32, view.height * .55)
                    : Offset(view.width / 2, view.height * 394 / 852),
                width: side,
                height: side,
              );
              return Stack(
                fit: StackFit.expand,
                children: [
                  if (phase == _Phase.aiming || locked)
                    ExcludeSemantics(child: widget.scanner.picture()),
                  IgnorePointer(
                    child: AnimatedOpacity(
                      duration: pace,
                      opacity: phase == _Phase.aiming || locked ? 0 : 1,
                      child: const ColoredBox(color: Color(0xff0b0c0f)),
                    ),
                  ),
                  const IgnorePointer(
                    child: DecoratedBox(
                      decoration: BoxDecoration(
                        gradient: LinearGradient(
                          begin: Alignment.topCenter,
                          end: Alignment.bottomCenter,
                          colors: [
                            Color(0xaa000000),
                            Color(0x00000000),
                            Color(0x00000000),
                            Color(0xcc000000),
                          ],
                          stops: [0, .24, .6, 1],
                        ),
                      ),
                    ),
                  ),
                  if (!blocked)
                    AnimatedPositioned.fromRect(
                      duration: pace,
                      curve: const Cubic(.2, 1.4, .4, 1),
                      rect: _around(view, resting),
                      child: IgnorePointer(
                        child: CustomPaint(painter: _Corners(lit: locked)),
                      ),
                    ),
                  Positioned(
                    left: safe.left + 16,
                    top: safe.top + (wide ? 8 : 5),
                    child: Press(
                      w.commonClose,
                      () => _leave(null),
                      const _Glass(
                        radius: 22,
                        child: SizedBox.square(
                          dimension: 44,
                          child: Center(
                            child: WpGlyph(
                              Icons.close_rounded,
                              size: 22,
                              color: Colors.white,
                            ),
                          ),
                        ),
                      ),
                      radius: 22,
                    ),
                  ),
                  Positioned(
                    left: safe.left + 70,
                    right: safe.right + 70,
                    top: safe.top + (wide ? 8 : 5),
                    child: SizedBox(
                      height: 44,
                      child: Center(
                        child: Semantics(
                          header: true,
                          child: Text(
                            w.perchScan,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: type(
                              17,
                              weight: FontWeight.w600,
                              tracking: -.2,
                              height: 1.2,
                              color: Colors.white,
                            ),
                          ),
                        ),
                      ),
                    ),
                  ),
                  Positioned(
                    left: wide ? view.width * .56 : 36,
                    right: wide ? safe.right + 24 : 36,
                    top: safe.top + 60,
                    bottom: wide ? safe.bottom + 16 : safe.bottom + 10,
                    child: Align(
                      alignment: wide
                          ? Alignment.center
                          : blocked
                          ? const Alignment(0, .1)
                          : Alignment.bottomCenter,
                      child: words,
                    ),
                  ),
                ],
              );
            },
          ),
        ),
      ),
    );
  }

  Rect _around(Size view, Rect resting) {
    final seen = place;
    if (phase != _Phase.locked || seen == null) return resting;
    final code = Rect.fromLTWH(
      seen.left * view.width,
      seen.top * view.height,
      seen.width * view.width,
      seen.height * view.height,
    );
    final side = (code.longestSide * 1.14).clamp(96.0, view.shortestSide - 32);
    return Rect.fromCenter(center: code.center, width: side, height: side);
  }
}

class _Capsule extends StatelessWidget {
  const _Capsule(this.label, this.run);
  final String label;
  final VoidCallback run;
  @override
  Widget build(BuildContext context) => Press(
    label,
    run,
    _Glass(
      radius: 24,
      child: ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 48),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 8),
          child: Center(
            widthFactor: 1,
            heightFactor: 1,
            child: Text(
              label,
              textAlign: TextAlign.center,
              style: type(
                PhoneText.body.size,
                weight: FontWeight.w600,
                height: 1.25,
                color: Colors.white,
              ),
            ),
          ),
        ),
      ),
    ),
    radius: 24,
  );
}

class _Glass extends StatelessWidget {
  const _Glass({required this.radius, required this.child});
  final double radius;
  final Widget child;
  @override
  Widget build(BuildContext context) => DecoratedBox(
    decoration: BoxDecoration(
      color: const Color(0x8c3a3a40),
      borderRadius: BorderRadius.circular(radius),
      border: Border.all(width: .5, color: const Color(0x40ffffff)),
    ),
    child: child,
  );
}

class _Corners extends CustomPainter {
  const _Corners({required this.lit});
  final bool lit;

  @override
  void paint(Canvas canvas, Size size) {
    const arm = 44.0, bend = 20.0, thick = 4.0;
    final corner = Path()
      ..moveTo(thick / 2, arm)
      ..lineTo(thick / 2, bend)
      ..arcToPoint(
        const Offset(bend, thick / 2),
        radius: const Radius.circular(bend - thick / 2),
      )
      ..lineTo(arm, thick / 2);
    final brush = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = thick;
    for (final (x, y) in const [
      (1.0, 1.0),
      (-1.0, 1.0),
      (1.0, -1.0),
      (-1.0, -1.0),
    ]) {
      canvas
        ..save()
        ..translate(x < 0 ? size.width : 0, y < 0 ? size.height : 0)
        ..scale(x, y);
      if (lit) {
        canvas.drawPath(
          corner,
          Paint()
            ..style = PaintingStyle.stroke
            ..strokeWidth = thick
            ..color = const Color(0xffffb93b)
            ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 8),
        );
      }
      canvas
        ..drawPath(
          corner,
          brush..color = lit ? const Color(0xffffd36b) : Colors.white,
        )
        ..restore();
    }
  }

  @override
  bool shouldRepaint(_Corners oldDelegate) => oldDelegate.lit != lit;
}
