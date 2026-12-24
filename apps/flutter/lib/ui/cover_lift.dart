import 'dart:async';
import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/gestures.dart' show kTouchSlop;
import 'package:flutter/physics.dart';
import 'package:flutter/rendering.dart';
import 'package:material_ui/material_ui.dart';

import 'tones.dart';

abstract final class LiftLook {
  static const wait = Duration(milliseconds: 680);
  static const swells = Duration(milliseconds: 700);
  static const swell = Interval(1 / 14, 1, curve: Curves.easeOut);
  static const swelling = 14.6, lifting = 25.7, most = 1.15, sharpens = 1.015;
  static const rises = SpringDescription(mass: 1, stiffness: 1089, damping: 66);
  static const lands = SpringDescription(
    mass: 1,
    stiffness: 361,
    damping: 26.6,
  );
  static const dims = Duration(milliseconds: 200);
  static const clears = Duration(milliseconds: 280);
  static const dimming = Cubic(.4, .5, .5, .9);
  static const clearing = Cubic(.3, .5, .4, 1);
  static const gap = 16.0, side = 16.0, smallest = .4;

  static double waiting(Size cover) => _grown(cover, swelling);
  static double lifted(Size cover) => _grown(cover, lifting);

  static double _grown(Size cover, double by) =>
      cover.isEmpty ? 1 : math.min(most, 1 + by / cover.longestSide);

  static double shade(Tones tones) => tones == Tones.paper ? .2 : .48;

  static Rect place(Rect rest, {required double menu, required Rect room}) {
    final space = room.height - gap - menu;
    final grown = lifted(rest.size);
    final tall = rest.height * grown;
    final fits = math.max(smallest, math.min(1.0, space / tall));
    final size = rest.size * grown * fits;
    final cover = _within(
      Rect.fromCenter(
        center: rest.center,
        width: size.width,
        height: size.height,
      ),
      room,
    );
    final up = cover.bottom + gap + menu - room.bottom;
    final down = room.top + gap + menu - cover.top;
    if (up <= 0 || down <= 0) return cover;
    return cover.shift(Offset(0, up <= down ? -up : down));
  }

  static Rect _within(Rect cover, Rect room) => cover.shift(
    Offset(
      _into(cover.left, cover.right, room.left, room.right),
      _into(cover.top, cover.bottom, room.top, room.bottom),
    ),
  );

  static double _into(double start, double end, double from, double to) =>
      end - start > to - from
      ? (from + to - start - end) / 2
      : math.max(0, from - start) - math.max(0, end - to);
}

class LiftedPicture {
  LiftedPicture(this.image, this.rest, this.grown);
  final ui.Image image;
  final Rect rest;
  final double grown;
  final shown = ValueNotifier(true);
  late Rect now = Rect.fromCenter(
    center: rest.center,
    width: rest.width * grown,
    height: rest.height * grown,
  );

  void dispose() {
    image.dispose();
    shown.dispose();
  }
}

class CoverHold {
  CoverHold(TickerProvider ticker)
    : size = AnimationController.unbounded(vsync: ticker, value: 1) {
    size.addListener(_grew);
  }

  final AnimationController size;
  final sharp = ValueNotifier(false);
  _CoverLiftState? _cover;
  LiftedPicture? _picture;
  int? _finger;
  Offset _from = Offset.zero, _moved = Offset.zero;
  double _given = 1;

  static CoverHold? of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<CoverHoldScope>()?.hold;

  Offset get moved => _given == 1
      ? Offset.zero
      : _moved * ((size.value - 1) / (_given - 1)).clamp(0.0, 1.0);

  Size get _still => switch (_cover?.context.findRenderObject()) {
    final RenderBox box when box.hasSize => box.size,
    _ => Size.zero,
  };

  void _grew() {
    if (_finger != null && size.value > LiftLook.sharpens) sharp.value = true;
  }

  void press(PointerDownEvent touch, {required bool still}) {
    if (_finger != null || _picture != null || still) return;
    _finger = touch.pointer;
    _from = touch.position;
    size
        .animateTo(
          LiftLook.waiting(_still),
          duration: LiftLook.swells,
          curve: LiftLook.swell,
        )
        .ignore();
  }

  void move(PointerMoveEvent touch) {
    if ((touch.position - _from).distance > kTouchSlop) letGo(touch);
  }

  void letGo(PointerEvent touch) {
    if (touch.pointer != _finger) return;
    _finger = null;
    if (_picture == null) _settle();
  }

  void _settle() => unawaited(
    size
        .animateWith(
          SpringSimulation(LiftLook.lands, size.value, 1, 0, snapToEnd: true),
        )
        .then((_) => sharp.value = false),
  );

  LiftedPicture? raise(RenderBox overlay, double ratio) {
    final cover = _cover?.context.findRenderObject();
    final sheet = _cover?._sheet.currentContext?.findRenderObject();
    if (cover is! RenderBox || sheet is! RenderLiftSheet) return null;
    final image = sheet.copy(ratio * LiftLook.lifted(cover.size));
    if (image == null) return null;
    final picture = LiftedPicture(
      image,
      MatrixUtils.transformRect(
        cover.getTransformTo(overlay),
        Offset.zero & cover.size,
      ),
      size.value,
    );
    _picture = picture;
    size.value = 1;
    sheet.hidden = true;
    return picture;
  }

  void giveBack() {
    final picture = _picture;
    if (picture == null) return;
    _given = picture.now.width / picture.rest.width;
    _moved = picture.now.center - picture.rest.center;
    size.value = _given;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (_picture != picture) return;
      picture.shown.value = false;
      _show();
      _settle();
    });
  }

  void land(LiftedPicture picture) {
    if (_picture != picture) return;
    sharp.value = false;
    _show();
  }

  void _show() {
    _picture = null;
    final sheet = _cover?._sheet.currentContext?.findRenderObject();
    if (sheet is RenderLiftSheet) sheet.hidden = false;
  }

  void dispose() {
    _picture = null;
    _cover = null;
    size.dispose();
    sharp.dispose();
  }
}

class CoverHoldScope extends InheritedWidget {
  const CoverHoldScope(this.hold, {required super.child, super.key});
  final CoverHold? hold;

  @override
  bool updateShouldNotify(CoverHoldScope old) => old.hold != hold;
}

class CoverDetail extends InheritedWidget {
  const CoverDetail(this.scale, {required super.child, super.key});
  final double scale;

  static double of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<CoverDetail>()?.scale ?? 1;

  @override
  bool updateShouldNotify(CoverDetail old) => old.scale != scale;
}

class CoverLift extends StatefulWidget {
  const CoverLift(this.child, {super.key});
  final Widget child;

  @override
  State<CoverLift> createState() => _CoverLiftState();
}

class _CoverLiftState extends State<CoverLift> {
  final _sheet = GlobalKey();
  CoverHold? _hold;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final hold = CoverHold.of(context);
    if (hold == _hold) return;
    _leave();
    _hold = hold?.._cover = this;
  }

  void _leave() {
    if (_hold?._cover == this) _hold?._cover = null;
  }

  @override
  void dispose() {
    _leave();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final hold = _hold;
    if (hold == null) return widget.child;
    return AnimatedBuilder(
      animation: hold.size,
      child: _LiftSheet(
        key: _sheet,
        child: ValueListenableBuilder(
          valueListenable: hold.sharp,
          child: widget.child,
          builder: (_, sharp, child) =>
              CoverDetail(sharp ? LiftLook.most : 1, child: child!),
        ),
      ),
      builder: (_, child) {
        final size = hold.size.value, moved = hold.moved;
        return Transform(
          alignment: Alignment.center,
          transform: Matrix4.translationValues(moved.dx, moved.dy, 0)
            ..scaleByDouble(size, size, 1, 1),
          child: child,
        );
      },
    );
  }
}

class _LiftSheet extends SingleChildRenderObjectWidget {
  const _LiftSheet({required super.child, super.key});

  @override
  RenderLiftSheet createRenderObject(BuildContext context) => RenderLiftSheet();
}

class RenderLiftSheet extends RenderProxyBox {
  static const shadow = 40.0;
  bool _hidden = false;

  bool get hidden => _hidden;
  set hidden(bool value) {
    if (value == _hidden) return;
    _hidden = value;
    markNeedsPaint();
  }

  ui.Image? copy(double ratio) {
    if (!attached || !hasSize || size.isEmpty) return null;
    final layer = OffsetLayer();
    final area = (Offset.zero & size).inflate(shadow);
    final page = _LiftPage(layer, area);
    super.paint(page, Offset.zero);
    page.finish();
    final image = layer.toImageSync(area, pixelRatio: ratio);
    layer.dispose();
    markNeedsPaint();
    return image;
  }

  @override
  void paint(PaintingContext context, Offset offset) {
    if (!_hidden) super.paint(context, offset);
  }
}

class _LiftPage extends PaintingContext {
  _LiftPage(super.containerLayer, super.estimatedBounds);

  void finish() => stopRecordingIfNeeded();
}
