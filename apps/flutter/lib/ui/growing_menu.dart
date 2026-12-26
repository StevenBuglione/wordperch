import 'dart:async';
import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../domain/menu_drop.dart';
import '../domain/menu_rise.dart';
import '../domain/submenu_step.dart';
import 'access_scope.dart';
import 'adaptive.dart';
import 'glass_hold.dart';
import 'glass_ink.dart';
import 'glass_layer.dart' show GlassBend;
import 'glass_surface.dart';
import 'growing_glass.dart';
import 'haptics.dart';
import 'menu_give.dart';
import 'menu_motion.dart';
import 'menu_placement.dart';
import 'menu_source.dart';
import 'motion.dart';
import 'tokens.dart';

class MenuRoute<T> extends RawDialogRoute<T> {
  MenuRoute({
    required super.pageBuilder,
    required super.barrierLabel,
    required super.barrierColor,
    required this.opening,
    required this.closing,
    this.motion,
  }) : super(
         barrierDismissible: true,
         transitionDuration: opening,
         transitionBuilder: (_, _, _, child) => child,
       );
  final Duration opening, closing;
  final MenuMotion? motion;

  @override
  void install() {
    super.install();
    FocusManager.instance.addEarlyKeyEventHandler(_escape);
  }

  @override
  void dispose() {
    FocusManager.instance.removeEarlyKeyEventHandler(_escape);
    super.dispose();
  }

  KeyEventResult _escape(KeyEvent event) {
    if (event is! KeyDownEvent ||
        event.logicalKey != LogicalKeyboardKey.escape ||
        !isCurrent) {
      return KeyEventResult.ignored;
    }
    unawaited(navigator!.maybePop());
    return KeyEventResult.handled;
  }

  @override
  Simulation? createSimulation({required bool forward}) {
    motion?.shown = animation;
    return forward ? motion?.open() : motion?.close();
  }

  @override
  Duration get reverseTransitionDuration => closing;
}

MenuRoute<T> menuRoute<T>(
  BuildContext context, {
  required RoutePageBuilder page,
  required String dismiss,
  required Color barrier,
  MenuSource? source,
  bool grows = false,
  bool held = false,
}) {
  final phone = displayOf(context).mobile;
  final still = MediaQuery.disableAnimationsOf(context);
  final usual = motion(context, 340);
  final before = source?.menu;
  return MenuRoute<T>(
    pageBuilder: page,
    barrierLabel: dismiss,
    barrierColor: barrier,
    opening: !phone
        ? usual
        : still
        ? crossfade
        : held
        ? MenuRise.opens.time
        : MenuDrop.opens.time,
    closing: !phone
        ? usual
        : still
        ? crossfade
        : held
        ? MenuRise.closes.time
        : MenuDrop.closes.time,
    motion: !phone || still
        ? null
        : held
        ? MenuMotion.held()
        : grows
        ? MenuMotion(
            joined:
                !AccessScope.opaque(context) && GlassBend.ready.value != null,
            plain: source?.plain ?? false,
            caught: before?.closing ?? false ? before : null,
          )
        : null,
  );
}

Future<T?> openMenu<T>(
  BuildContext context, {
  required RoutePageBuilder page,
  required String dismiss,
  required Color barrier,
  MenuSource? source,
  Listenable? leaving,
  bool grows = false,
  bool held = false,
}) {
  if (displayOf(context).mobile) Haptics.open();
  final route = menuRoute<T>(
    context,
    page: page,
    dismiss: dismiss,
    barrier: barrier,
    source: source,
    grows: grows,
    held: held,
  );
  final navigator = Navigator.of(context);
  void leave() {
    if (route.isActive) navigator.removeRoute(route);
  }

  leaving?.addListener(leave);
  route.completed.whenComplete(() => leaving?.removeListener(leave)).ignore();
  final chosen = navigator.push(route);
  if (route.animation case final shown?) {
    source?.become(shown, route.completed, route.motion);
  }
  return chosen;
}

abstract interface class MenuStage {
  ProxyAnimation get behind;
  double? get leaves;
  bool get held;
  void redrawn();
  Rect placeIn(RenderBox overlay);
  Rect buttonIn(RenderBox overlay);

  static MenuStage? of(BuildContext context) =>
      context.findAncestorStateOfType<_GrowingMenuState>();
}

class MenuContent extends SingleChildRenderObjectWidget {
  const MenuContent({required super.child, super.key});

  @override
  RenderObject createRenderObject(BuildContext context) =>
      _RenderContent(MenuStage.of(context));

  @override
  void updateRenderObject(BuildContext context, RenderObject renderObject) =>
      (renderObject as _RenderContent).stage = MenuStage.of(context);
}

class _RenderContent extends RenderProxyBox {
  _RenderContent(this.stage);
  MenuStage? stage;

  @override
  void markNeedsPaint() {
    super.markNeedsPaint();
    if (attached) stage?.redrawn();
  }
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

class _GrowingMenuState extends State<GrowingMenu>
    with TickerProviderStateMixin
    implements MenuStage {
  final _sheet = SnapshotController();
  late DropInkPainter _ink = _inkFor(widget.animation);
  ui.Image? _icon;
  static const _fills = 2, _room = 4 * UiSize.iconButton;
  bool _still = false, _spoken = false;
  int _frame = 0;
  double _ratio = 1;
  MenuMotion? _motion;
  final _scroll = ScrollController();
  late final _give = MenuGive(
    this,
    menu: _box,
    held: _held,
    scrolls: () => _scroll.positions.any(
      (at) => at.hasContentDimensions && at.maxScrollExtent > 0,
    ),
    still: () => _still,
    behind: behind,
  );

  @override
  final behind = ProxyAnimation(kAlwaysDismissedAnimation);

  @override
  double? get leaves => _motion?.leaves;

  @override
  bool get held => _motion?.held ?? false;

  @override
  void redrawn() {
    if (_sheet.allowSnapshotting) _sheet.clear();
  }

  @override
  Rect placeIn(RenderBox overlay) => switch (_box()) {
    final box? => box.localToGlobal(Offset.zero, ancestor: overlay) & box.size,
    null => Rect.zero,
  };

  @override
  Rect buttonIn(RenderBox overlay) =>
      widget.start.button.shift(placeIn(overlay).topLeft);

  late Listenable _moving = _movingWith(widget.animation);

  Listenable _movingWith(Animation<double> animation) =>
      Listenable.merge([animation, _give.motion]);

  RenderBox? _box() => switch (context.findRenderObject()) {
    final RenderBox box when box.hasSize => box,
    _ => null,
  };

  Offset _held() {
    final size = _box()?.size;
    if (size == null || size.isEmpty) return Offset.zero;
    final from = widget.start.button.center - size.center(Offset.zero);
    return Offset(
      (from.dx / (size.width / 2)).clamp(-1.0, 1.0),
      (from.dy / (size.height / 2)).clamp(-1.0, 1.0),
    );
  }

  RRect _carried(Size size, RRect part) => _give.rests
      ? part
      : RRect.fromRectAndRadius(
          _give.carry(Offset.zero & size, part.outerRect),
          part.tlRadius,
        );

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
    _ratio = MediaQuery.devicePixelRatioOf(context);
    _motion = switch (ModalRoute.of(context)) {
      MenuRoute(:final motion) => motion,
      _ => null,
    };
    if (_motion case final motion? when motion.taken || motion.held) {
      _frame = _fills;
    }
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
    _moving = _movingWith(widget.animation);
    WidgetsBinding.instance.addPostFrameCallback((_) => before.dispose());
    _turned(widget.animation.status);
  }

  @override
  void dispose() {
    widget.animation
      ..removeStatusListener(_turned)
      ..removeListener(_ticked);
    _give.dispose();
    _scroll.dispose();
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

  void _copy() => _sheet.allowSnapshotting =
      _moves && _frame >= _fills && (_motion?.writes ?? true);

  void _turned(AnimationStatus status) {
    if (status == AnimationStatus.completed && (!_spoken || _frame < _fills)) {
      setState(() {
        _frame = _fills;
        _spoken = true;
      });
    }
    _icon?.dispose();
    _icon = null;
    _copy();
  }

  ui.Image? _drawn(double ratio) => _icon ??= widget.source?.face(ratio);

  Rect _button(Size size) {
    const seed = UiSize.iconButton;
    final button = widget.start.button;
    if (widget.source != null || MenuSource.fits(button.size)) return button;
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

  DropPose _pose(Size size) {
    if (_motion case final motion?) {
      return motion.pose((
        button: motion.held ? widget.start.button : _button(size),
        menu: Offset.zero & size,
        joined: motion.joined && widget.source != null,
      ));
    }
    return MenuDrop.opens.at(
      _still ? 1 : widget.animation.value,
      button: _button(size),
      menu: Offset.zero & size,
      joined: false,
    );
  }

  double _presence() {
    final shown = widget.animation.value;
    if (_still) return shown;
    if (_motion?.left ?? false) return 0;
    if (widget.source?.plain == false) return 1;
    return _motion?.presence ?? shown;
  }

  @override
  Widget build(BuildContext context) => Listener(
    behavior: HitTestBehavior.opaque,
    child: PrimaryScrollController(
      controller: _scroll,
      child: GrowingGlass.sized(
        motion: _moving,
        shape: (size) => _carried(size, _pose(size).body),
        tip: (size) => switch (_pose(size).tip) {
          final tip? => _carried(size, tip),
          null => null,
        },
        melt: () => switch (context.size) {
          final size? => _pose(size).melt,
          null => 0,
        },
        frost: (size) => _pose(size).frost,
        presence: _presence,
        child: GlassCarry(
          _give,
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
                        child: FadeTransition(
                          opacity: behind.drive(
                            Tween(begin: 1, end: 1 - SubmenuStep.dims),
                          ),
                          child: OnGlass(child: widget.child),
                        ),
                      )
                    : const SizedBox(height: _room),
              ),
            ),
          ),
        ),
      ),
    ),
  );
}
