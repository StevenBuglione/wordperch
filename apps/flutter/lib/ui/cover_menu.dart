import 'dart:math' as math;

import 'package:flutter/rendering.dart';
import 'package:material_ui/material_ui.dart';

import 'cover_lift.dart';
import 'glass_menu.dart';
import 'growing_menu.dart';
import 'motion.dart';
import 'tones.dart';

Future<T?> showCoverMenu<T>(
  BuildContext context,
  CoverHold hold, {
  required String dismiss,
  required double width,
  required WidgetBuilder builder,
}) {
  final navigator = Navigator.of(context);
  final overlay = navigator.overlay!.context.findRenderObject()! as RenderBox;
  final tones = Tones.of(context);
  final picture = hold.raise(overlay, MediaQuery.devicePixelRatioOf(context));
  if (picture == null) {
    return showGlassPopover<T>(
      context,
      dismiss: dismiss,
      origin: AlignmentDirectional.topCenter,
      width: width,
      builder: builder,
    );
  }
  return openMenu<T>(
    context,
    dismiss: dismiss,
    barrier: Colors.transparent,
    grows: true,
    page: (context, animation, _) => ToneScope(
      tones,
      child: CoverMenu(hold, picture, animation, width, builder),
    ),
  );
}

class CoverMenu extends StatefulWidget {
  const CoverMenu(
    this.hold,
    this.picture,
    this.animation,
    this.width,
    this.builder, {
    super.key,
  });
  final CoverHold hold;
  final LiftedPicture picture;
  final Animation<double> animation;
  final double width;
  final WidgetBuilder builder;

  @override
  State<CoverMenu> createState() => CoverMenuState();
}

class CoverMenuState extends State<CoverMenu> with TickerProviderStateMixin {
  late final _dim = AnimationController(
    vsync: this,
    animationBehavior: AnimationBehavior.preserve,
  );
  late final _rise = AnimationController.unbounded(
    vsync: this,
    value:
        (widget.picture.grown - 1) /
        (LiftLook.lifted(widget.picture.rest.size) - 1),
  );
  late final _shift = AnimationController.unbounded(vsync: this, value: 1);
  bool _still = false, _opens = false, _closes = false;
  double _menu = 0;
  Rect _room = Rect.zero;
  Rect? _from, _to;

  LiftedPicture get _picture => widget.picture;
  double get dim => _dim.value;
  Tones get tones => Tones.of(context);

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _still = MediaQuery.disableAnimationsOf(context);
    final size = MediaQuery.sizeOf(context);
    final safe = MediaQuery.viewPaddingOf(context);
    _room = Rect.fromLTRB(
      math.max(LiftLook.side, safe.left),
      safe.top + LiftLook.gap,
      size.width - math.max(LiftLook.side, safe.right),
      size.height - safe.bottom - LiftLook.gap,
    );
    _placed();
    if (_opens) return;
    _opens = true;
    widget.animation.addStatusListener(_turned);
    if (ModalRoute.of(context) case final TransitionRoute<Object?> route) {
      route.completed.whenComplete(() {
        widget.hold.land(_picture);
      }).ignore();
    }
    _shade(1, LiftLook.dims, LiftLook.dimming);
    if (!_still) _rise.spring(1, LiftLook.rises, still: false, speed: 0);
  }

  void _shade(double to, Duration time, Curve curve) => _dim
      .animateTo(
        to,
        duration: _still ? crossfade : time,
        curve: _still ? Curves.linear : curve,
      )
      .ignore();

  void _turned(AnimationStatus status) {
    if (status == AnimationStatus.dismissed) widget.hold.land(_picture);
    if (status != AnimationStatus.reverse || _closes) return;
    _closes = true;
    _shade(0, LiftLook.clears, LiftLook.clearing);
    if (!_still) _rise.spring(0, LiftLook.lands, still: false, speed: 0);
  }

  void _placed() {
    final next = _still
        ? _picture.rest
        : LiftLook.place(_picture.rest, menu: _menu, room: _room);
    if (next == _to) return;
    _from = _to == null ? next : _place;
    _to = next;
    if (_from == next) return;
    _shift.value = 0;
    _shift.spring(1, LiftLook.rises, still: _still, speed: 0);
  }

  Rect get _place => Rect.lerp(_from, _to, _shift.value)!;

  Rect _now() => _picture.now = Rect.lerp(
    _picture.rest,
    _place,
    _still ? 0 : _rise.value,
  )!;

  void _measured(double height) {
    if (!mounted || _closes || height == _menu) return;
    setState(() {
      _menu = height;
      _placed();
    });
  }

  @override
  void dispose() {
    widget.animation.removeStatusListener(_turned);
    _dim.dispose();
    _rise.dispose();
    _shift.dispose();
    _picture.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Stack(
    fit: StackFit.expand,
    children: [
      GestureDetector(
        behavior: HitTestBehavior.opaque,
        excludeFromSemantics: true,
        onTap: () {
          if (ModalRoute.isCurrentOf(context) == true) Navigator.pop(context);
        },
        child: CustomPaint(
          painter: _HeldPainter(
            _picture,
            place: _now,
            shade: () => _dim.value * LiftLook.shade(tones),
            moves: Listenable.merge([_dim, _rise, _shift, _picture.shown]),
          ),
        ),
      ),
      GlassMenuPanel(
        EdgeInsets.symmetric(
          vertical: _still ? 0 : LiftLook.gap - 8,
        ).inflateRect(_to!),
        AlignmentDirectional.topCenter,
        widget.width,
        widget.animation,
        (context) => _Measured(_measured, child: widget.builder(context)),
      ),
    ],
  );
}

class _HeldPainter extends CustomPainter {
  const _HeldPainter(
    this.picture, {
    required this.place,
    required this.shade,
    required Listenable moves,
  }) : super(repaint: moves);
  final LiftedPicture picture;
  final ValueGetter<Rect> place;
  final ValueGetter<double> shade;

  @override
  void paint(Canvas canvas, Size size) {
    canvas.drawRect(
      Offset.zero & size,
      Paint()..color = Color.fromRGBO(0, 0, 0, shade()),
    );
    final now = place();
    if (!picture.shown.value) return;
    final image = picture.image;
    canvas.drawImageRect(
      image,
      Rect.fromLTWH(0, 0, image.width.toDouble(), image.height.toDouble()),
      now.inflate(RenderLiftSheet.shadow * now.width / picture.rest.width),
      Paint()..filterQuality = FilterQuality.medium,
    );
  }

  @override
  bool shouldRepaint(_HeldPainter old) => old.picture != picture;
}

class _Measured extends SingleChildRenderObjectWidget {
  const _Measured(this.tell, {required super.child});
  final ValueChanged<double> tell;

  @override
  RenderObject createRenderObject(BuildContext context) =>
      _RenderMeasured(tell);

  @override
  void updateRenderObject(BuildContext context, _RenderMeasured box) =>
      box.tell = tell;
}

class _RenderMeasured extends RenderProxyBox {
  _RenderMeasured(this.tell);
  ValueChanged<double> tell;
  double? _told;

  @override
  void performLayout() {
    super.performLayout();
    if (_told == size.height) return;
    final height = _told = size.height;
    WidgetsBinding.instance.addPostFrameCallback((_) => tell(height));
  }
}
