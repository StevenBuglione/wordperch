import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import 'access_scope.dart';
import 'adaptive.dart';
import 'glass_hold.dart';
import 'glass_ink.dart';
import 'glass_pane.dart';
import 'ground_sheet.dart';
import 'menu_motion.dart';
import 'tones.dart';

export 'glass_pane.dart' show GlassGroup;

class GlassSurface extends StatefulWidget {
  const GlassSurface({
    super.key,
    required this.child,
    this.radius = 100,
    this.overArtwork = false,
    this.heavy = false,
  });
  const GlassSurface.dock({super.key, required this.child, this.radius = 100})
    : overArtwork = true,
      heavy = false;
  final Widget child;
  final bool overArtwork, heavy;
  final double radius;

  static Color quiet(BuildContext context, Color usual) =>
      displayOf(context).mobile && Tones.of(context) == Tones.paper
      ? quietOnPaper
      : usual;
  static Color selection(BuildContext context) => switch (Tones.of(context)) {
    Tones.paper => const Color(0xff0057a8),
    Tones.contrast => Colors.white,
    _ => phoneTint,
  };

  @override
  State<GlassSurface> createState() => _GlassSurfaceState();
}

abstract interface class MenuSource {
  Rect placeIn(RenderBox overlay);
  MenuMotion? get menu;
  void become(Animation<double> menu, Future<void> gone, [MenuMotion? motion]);
  ui.Image? face(double ratio);

  static MenuSource? of(BuildContext trigger) {
    final above = trigger.findAncestorStateOfType<_GlassSurfaceState>();
    if (above != null) return above._small ? above : null;
    if (!fits(trigger.size)) return null;
    _GlassSurfaceState? found;
    void look(Element element) {
      if (found != null) return;
      if (element case StatefulElement(state: final _GlassSurfaceState glass)) {
        found = glass;
      } else {
        element.visitChildren(look);
      }
    }

    (trigger as Element).visitChildren(look);
    return found != null && found!._small ? found : null;
  }

  static bool fits(Size? size) =>
      size != null && size.shortestSide <= 64 && size.longestSide <= 132;
}

class _GlassSurfaceState extends State<GlassSurface>
    with TickerProviderStateMixin
    implements MenuSource {
  final _light = ValueNotifier<GlassTouch?>(null);
  GlassHold? _held;
  int? _pointer;
  Animation<double>? _menu;
  MenuMotion? _motion;
  final _sheet = GlobalKey();
  bool _glass = false, _away = false;

  bool get _small => _glass && MenuSource.fits(context.size);

  @override
  Rect placeIn(RenderBox overlay) {
    final box = context.findRenderObject()! as RenderBox;
    return MatrixUtils.transformRect(
      box.getTransformTo(overlay),
      Offset.zero & box.size,
    );
  }

  @override
  MenuMotion? get menu => _motion;

  @override
  void become(Animation<double> menu, Future<void> gone, [MenuMotion? motion]) {
    _leave();
    _motion = motion;
    menu.addStatusListener(_returned);
    setState(() => _menu = menu);
    gone.whenComplete(() {
      if (mounted && _menu == menu) setState(_leave);
    }).ignore();
  }

  void _returned(AnimationStatus status) {
    if (status == AnimationStatus.dismissed) setState(_leave);
  }

  void _leave() {
    _menu?.removeStatusListener(_returned);
    _menu = null;
    _motion = null;
  }

  @override
  ui.Image? face(double ratio) => _away
      ? null
      : switch (_sheet.currentContext?.findRenderObject()) {
          final RenderInkSheet sheet => sheet.copy(ratio),
          _ => null,
        };

  @override
  void deactivate() {
    _away = true;
    super.deactivate();
  }

  @override
  void activate() {
    super.activate();
    _away = false;
  }

  void _end(PointerEvent event) {
    if (_pointer != event.pointer) return;
    _pointer = null;
    _light.value = null;
    _held?.release(event);
  }

  bool get _swells {
    final size = context.size;
    return size != null && size.shortestSide <= 64;
  }

  @override
  void dispose() {
    _pointer = null;
    _leave();
    _held?.dispose();
    _light.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final phone = displayOf(context).mobile;
    final radius = widget.radius;
    final corners = BorderRadius.circular(radius);
    _glass =
        phone && !OnGlass.of(context) && !FloatingControls._absent(context);
    if (phone && !_glass) {
      return DecoratedBox(
        decoration: ShapeDecoration(
          shape: RoundedSuperellipseBorder(
            borderRadius: corners,
            side: tone == Tones.contrast
                ? BorderSide(color: tone.ink.withValues(alpha: .7))
                : BorderSide.none,
          ),
          color: widget.overArtwork && !OnGlass.of(context)
              ? tone.raised.withValues(
                  alpha: AccessScope.opaque(context) ? 1 : .86,
                )
              : tabFill(tone),
        ),
        child: ClipRSuperellipse(borderRadius: corners, child: widget.child),
      );
    }
    final amount = GlassFade.of(context);
    final hold = _held ??= GlassHold(this);
    final still = MediaQuery.disableAnimationsOf(context);
    if (phone && !still) dropInk.prepare();
    Widget inside = ClipRSuperellipse(
      borderRadius: corners,
      child: phone
          ? InkSheet(
              key: _sheet,
              child: Groundless(child: widget.child),
            )
          : widget.child,
    );
    if (amount < 1) inside = Opacity(opacity: amount, child: inside);
    final menu = _menu;
    inside = AnimatedBuilder(
      animation: menu ?? kAlwaysCompleteAnimation,
      child: inside,
      builder: (_, child) => Opacity(
        opacity: menu == null
            ? 1
            : still
            ? 1 - menu.value
            : 0,
        child: child,
      ),
    );
    return GlassPane(
      shapes: (size) {
        final rest = Offset.zero & size, now = hold.place(rest);
        return [
          GlassShape(
            now,
            radius * now.shortestSide / rest.shortestSide,
            body: widget.heavy ? 1 : null,
          ),
        ];
      },
      motion: menu == null
          ? hold.motion
          : Listenable.merge([hold.motion, menu]),
      presence: () => menu == null
          ? amount
          : still
          ? amount * (1 - menu.value)
          : 0,
      touch: _light,
      child: OnGlass(
        child: Listener(
          behavior: HitTestBehavior.translucent,
          onPointerDown: phone || tone == Tones.phoneDark
              ? (event) {
                  if (_pointer != null) return;
                  _pointer = event.pointer;
                  _light.value = GlassTouch(event.localPosition, .13);
                  if (phone && _swells) hold.press(event, still: still);
                }
              : null,
          onPointerMove: (event) {
            if (_pointer != event.pointer || still) return;
            _light.value = GlassTouch(event.localPosition, .13);
            hold.move(event, still: still);
          },
          onPointerUp: _end,
          onPointerCancel: _end,
          child: GlassCarry(hold, child: inside),
        ),
      ),
    );
  }
}

class GlassFade extends InheritedWidget {
  const GlassFade(this.amount, {required super.child, super.key});
  final double amount;

  static double of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<GlassFade>()?.amount ?? 1;

  @override
  bool updateShouldNotify(GlassFade old) => old.amount != amount;
}

class FloatingControls extends InheritedWidget {
  const FloatingControls({required super.child, super.key});

  static bool _absent(BuildContext context) {
    if (context.getInheritedWidgetOfExactType<FloatingControls>() != null) {
      return false;
    }
    final page = Scrollable.maybeOf(context, axis: Axis.vertical);
    return page != null &&
        Navigator.maybeOf(page.context) == Navigator.maybeOf(context);
  }

  @override
  bool updateShouldNotify(FloatingControls old) => false;
}

class OnGlass extends InheritedWidget {
  const OnGlass({required super.child, super.key});

  static bool of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<OnGlass>() != null;

  @override
  bool updateShouldNotify(OnGlass old) => false;
}
