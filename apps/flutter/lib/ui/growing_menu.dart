import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../domain/menu_drop.dart';
import 'access_scope.dart';
import 'adaptive.dart';
import 'glass_ink.dart';
import 'glass_layer.dart' show GlassBend;
import 'glass_surface.dart';
import 'growing_glass.dart';
import 'haptics.dart';
import 'menu_placement.dart';
import 'menu_pull.dart';
import 'motion.dart';
import 'tokens.dart';

class MenuRoute<T> extends RawDialogRoute<T> {
  MenuRoute({
    required super.pageBuilder,
    required super.barrierLabel,
    required super.barrierColor,
    required this.opening,
    required this.closing,
  }) : super(
         barrierDismissible: true,
         transitionDuration: opening,
         transitionBuilder: (_, _, _, child) => child,
       );
  final Duration opening, closing;

  @override
  Duration get reverseTransitionDuration => closing;
}

MenuRoute<T> menuRoute<T>(
  BuildContext context, {
  required RoutePageBuilder page,
  required String dismiss,
  required Color barrier,
}) {
  final phone = displayOf(context).mobile;
  final still = MediaQuery.disableAnimationsOf(context);
  final usual = motion(context, 340);
  return MenuRoute<T>(
    pageBuilder: page,
    barrierLabel: dismiss,
    barrierColor: barrier,
    opening: !phone
        ? usual
        : still
        ? crossfade
        : MenuDrop.opens.time,
    closing: !phone
        ? usual
        : still
        ? crossfade
        : MenuDrop.closes.time,
  );
}

Future<T?> openMenu<T>(
  BuildContext context, {
  required RoutePageBuilder page,
  required String dismiss,
  required Color barrier,
  MenuSource? source,
  Listenable? leaving,
}) {
  if (displayOf(context).mobile) Haptics.press();
  final route = menuRoute<T>(
    context,
    page: page,
    dismiss: dismiss,
    barrier: barrier,
  );
  final navigator = Navigator.of(context);
  void leave() {
    if (route.isActive) navigator.removeRoute(route);
  }

  leaving?.addListener(leave);
  route.completed.whenComplete(() => leaving?.removeListener(leave)).ignore();
  final chosen = navigator.push(route);
  if (route.animation case final shown?) {
    source?.become(shown, route.completed);
  }
  return chosen;
}

class GrowingMenu extends StatefulWidget {
  const GrowingMenu(
    this.animation,
    this.start, {
    required this.child,
    this.source,
    super.key,
  });
  final MenuSource? source;
  final Animation<double> animation;
  final MenuStart start;
  final Widget child;

  @override
  State<GrowingMenu> createState() => _GrowingMenuState();
}

class _GrowingMenuState extends State<GrowingMenu> {
  final _sheet = SnapshotController();
  late DropInkPainter _ink = _inkFor(widget.animation);
  ui.Image? _icon;
  static const _fills = 2, _room = 4 * UiSize.iconButton;
  bool _closes = false, _still = false, _solid = false, _spoken = false;
  int _frame = 0;
  double _ratio = 1;

  DropInkPainter _inkFor(Animation<double> animation) => DropInkPainter(
    motion: animation,
    pose: _pose,
    icon: _drawn,
    ratio: () => _ratio,
    moves: () => _moves,
  );

  @override
  void initState() {
    super.initState();
    widget.animation
      ..addStatusListener(_turned)
      ..addListener(_ticked);
    _turned(widget.animation.status);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _still = MediaQuery.disableAnimationsOf(context);
    _solid = AccessScope.opaque(context);
    _ratio = MediaQuery.devicePixelRatioOf(context);
    if (!_moves || MediaQuery.accessibleNavigationOf(context)) {
      _frame = _fills;
      _spoken = true;
    }
    _copy();
  }

  @override
  void didUpdateWidget(GrowingMenu old) {
    super.didUpdateWidget(old);
    if (old.animation == widget.animation) return;
    old.animation
      ..removeStatusListener(_turned)
      ..removeListener(_ticked);
    widget.animation
      ..addStatusListener(_turned)
      ..addListener(_ticked);
    final before = _ink;
    _ink = _inkFor(widget.animation);
    WidgetsBinding.instance.addPostFrameCallback((_) => before.dispose());
    _turned(widget.animation.status);
  }

  @override
  void dispose() {
    widget.animation
      ..removeStatusListener(_turned)
      ..removeListener(_ticked);
    _ink.dispose();
    _sheet.dispose();
    _icon?.dispose();
    super.dispose();
  }

  bool get _moves => !_still && widget.animation.isAnimating;

  void _ticked() {
    if (_frame < _fills && ++_frame == _fills) setState(() {});
    _copy();
  }

  void _copy() =>
      _sheet.allowSnapshotting = _moves && _drop.writes(widget.animation.value);

  void _turned(AnimationStatus status) {
    switch (status) {
      case AnimationStatus.completed:
        _closes = true;
        if (!_spoken) setState(() => _spoken = true);
      case AnimationStatus.dismissed:
        _closes = false;
      case AnimationStatus.forward || AnimationStatus.reverse:
    }
    _icon?.dispose();
    _icon = null;
    _copy();
  }

  ui.Image? _drawn(double ratio) => _icon ??= widget.source?.face(ratio);

  Rect _button(Size size) {
    const seed = UiSize.iconButton;
    final button = widget.start.button;
    if (MenuSource.fits(button.size)) return button;
    final half = math.min(seed, button.shortestSide) / 2;
    final inner = button.deflate(half);
    final middle = size.center(Offset.zero);
    return Rect.fromCircle(
      center: Offset(
        middle.dx.clamp(inner.left, math.max(inner.left, inner.right)),
        middle.dy.clamp(inner.top, math.max(inner.top, inner.bottom)),
      ),
      radius: half,
    );
  }

  bool get _joins => !_solid && GlassBend.ready.value != null;

  MenuDrop get _drop => _closes && _joins ? MenuDrop.closes : MenuDrop.opens;

  DropPose _pose(Size size) {
    return _drop.at(
      _still ? 1 : widget.animation.value,
      button: _button(size),
      menu: Offset.zero & size,
      joined: widget.source != null && _joins,
    );
  }

  double _presence() {
    final shown = widget.animation.value;
    if (_still) return shown;
    if (widget.source != null) return 1;
    return (shown / (_closes ? .5 : .12)).clamp(0, 1);
  }

  @override
  Widget build(BuildContext context) => MenuPull(
    child: GrowingGlass.sized(
      motion: widget.animation,
      shape: (size) => _pose(size).body,
      tip: (size) => _pose(size).tip,
      melt: () => switch (context.size) {
        final size? => _pose(size).melt,
        null => 0,
      },
      frost: (size) => _pose(size).frost,
      presence: _presence,
      child: FadeTransition(
        opacity: _still ? widget.animation : kAlwaysCompleteAnimation,
        child: SnapshotWidget(
          controller: _sheet,
          painter: _ink,
          mode: SnapshotMode.permissive,
          child: ClipRSuperellipse(
            borderRadius: BorderRadius.circular(MenuDrop.corner),
            child: _frame >= _fills
                ? ExcludeSemantics(
                    excluding: !_spoken,
                    child: OnGlass(child: widget.child),
                  )
                : const SizedBox(height: _room),
          ),
        ),
      ),
    ),
  );
}
