import 'package:material_ui/material_ui.dart';

import 'access_scope.dart';
import 'adaptive.dart';
import 'glass_look.dart';
import 'glass_pane.dart';
import 'ground.dart';
import 'ground_sheet.dart';
import 'tones.dart';

export 'glass_pane.dart' show GlassGroup;

class GlassSurface extends StatefulWidget {
  const GlassSurface({
    super.key,
    required this.child,
    this.radius = 100,
    this.overArtwork = false,
  });
  const GlassSurface.dock({super.key, required this.child, this.radius = 100})
    : overArtwork = true;
  final Widget child;
  final bool overArtwork;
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

class _GlassSurfaceState extends State<GlassSurface> {
  final _light = ValueNotifier<GlassTouch?>(null);
  ValueNotifier<bool>? _pale;
  int? _pointer;

  void _end(PointerEvent event) {
    if (_pointer != event.pointer) return;
    _pointer = null;
    _light.value = null;
  }

  @override
  void dispose() {
    _pointer = null;
    _light.dispose();
    _pale?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final phone = displayOf(context).mobile;
    final radius = widget.radius;
    final corners = BorderRadius.circular(radius);
    if (phone && (OnGlass.of(context) || FloatingControls._absent(context))) {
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
    final amount = GlassFade._of(context);
    final still = MediaQuery.disableAnimationsOf(context);
    final look = GlassLook.of(context);
    final pale = _pale ??= ValueNotifier(look.pale);
    Widget inside = ClipRSuperellipse(
      borderRadius: corners,
      child: look.turns ? GlassInk(pale, child: widget.child) : widget.child,
    );
    if (amount < 1) inside = Opacity(opacity: amount, child: inside);
    return GlassPane(
      shapes: (size) => [GlassShape(Offset.zero & size, radius)],
      presence: () => amount,
      touch: _light,
      inks: [pale],
      child: OnGlass(
        child: Listener(
          behavior: HitTestBehavior.translucent,
          onPointerDown: phone || tone == Tones.phoneDark
              ? (event) {
                  if (_pointer != null) return;
                  _pointer = event.pointer;
                  _light.value = GlassTouch(event.localPosition, .13);
                }
              : null,
          onPointerMove: (event) {
            if (_pointer != event.pointer || still) return;
            _light.value = GlassTouch(event.localPosition, .13);
          },
          onPointerUp: _end,
          onPointerCancel: _end,
          child: inside,
        ),
      ),
    );
  }
}

class GlassInk extends StatelessWidget {
  const GlassInk(this.pale, {required this.child, super.key});
  final ValueNotifier<bool> pale;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final around = Tones.of(context);
    return Groundless(
      child: ValueListenableBuilder(
        valueListenable: pale,
        child: child,
        builder: (context, pale, child) {
          final tones = around.onGlass(pale: pale);
          return ToneScope(
            tones,
            around: around,
            child: IconTheme.merge(
              data: tones == around
                  ? const IconThemeData()
                  : IconThemeData(color: tones.ink),
              child: child!,
            ),
          );
        },
      ),
    );
  }
}

class VeilInk extends StatefulWidget {
  const VeilInk({required this.child, super.key});
  final Widget child;

  @override
  State<VeilInk> createState() => _VeilInkState();
}

class _VeilInkState extends State<VeilInk> implements GroundWatcher {
  GroundView? _view;
  ValueNotifier<bool>? _pale;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _view?.remove(this);
    _view = GroundSheet.of(context)?..add(this);
  }

  @override
  void dispose() {
    _view?.remove(this);
    _pale?.dispose();
    super.dispose();
  }

  @override
  void look(GroundView view, Duration now) {
    final box = context.findRenderObject(), sheet = view.box;
    if (sheet == null || box is! RenderBox || !box.attached || !box.hasSize) {
      return;
    }
    final spot = MatrixUtils.transformPoint(
      box.getTransformTo(sheet),
      box.size.center(Offset.zero),
    );
    final light = view.lightAt<Veil>(spot);
    _pale?.value = light == null
        ? Tones.of(context) == Tones.paper
        : light > .5;
  }

  @override
  Widget build(BuildContext context) => GlassInk(
    _pale ??= ValueNotifier(Tones.of(context) == Tones.paper),
    child: widget.child,
  );
}

class GlassFade extends InheritedWidget {
  const GlassFade(this.amount, {required super.child, super.key});
  final double amount;

  static double _of(BuildContext context) =>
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
