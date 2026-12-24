import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../domain/submenu_step.dart';
import 'glass_hold.dart';
import 'growing_glass.dart';
import 'growing_menu.dart';
import 'hold_slide.dart';
import 'menu_give.dart';
import 'menu_look.dart';
import 'menu_placement.dart';
import 'motion.dart';

mixin OpensSubmenu<T extends StatefulWidget, I> on State<T>
    implements TickerProvider {
  AnimationController? _step;
  AnimationController get step =>
      _step ??= AnimationController.unbounded(vsync: this)
        ..addStatusListener(_settled);
  final portal = OverlayPortalController();
  I? inside;
  Rect _row = Rect.zero;
  bool _open = false;

  bool get within => _open;

  RenderBox get _overlay =>
      Overlay.of(context).context.findRenderObject()! as RenderBox;

  void enter(I item, BuildContext row) {
    final box = row.findRenderObject()! as RenderBox;
    MenuStage.of(context)?.behind.parent = step;
    setState(() {
      _row = box.localToGlobal(Offset.zero, ancestor: _overlay) & box.size;
      inside = item;
      _open = true;
    });
    portal.show();
    _go(1);
  }

  void leave() {
    setState(() => _open = false);
    _go(0);
  }

  void _go(double to) {
    if (MediaQuery.disableAnimationsOf(context)) {
      step.animateTo(to, duration: crossfade);
    } else {
      step.spring(to, UiSpring.unfold, still: false);
    }
  }

  void _settled(AnimationStatus status) {
    if (status != AnimationStatus.completed || _open || !mounted) return;
    portal.hide();
    setState(() => inside = null);
  }

  @override
  void dispose() {
    _step?.dispose();
    super.dispose();
  }

  Widget withSubmenu(
    Widget menu, {
    required VoidCallback back,
    required VoidCallback out,
    required WidgetBuilder rows,
  }) => OverlayPortal(
    controller: portal,
    overlayChildBuilder: (context) => inside == null
        ? const SizedBox.shrink()
        : IgnorePointer(
            ignoring: !_open,
            child: Stack(
              fit: StackFit.expand,
              children: [
                GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  excludeFromSemantics: true,
                  onTapUp: (tap) =>
                      _onMenu(tap.globalPosition) ? back() : out(),
                ),
                _Submenu(
                  step: step,
                  row: _row,
                  stage: MenuStage.of(context),
                  overlay: () => _overlay,
                  open: _open,
                  child: Builder(builder: rows),
                ),
              ],
            ),
          ),
    child: ExcludeFocus(
      excluding: _open,
      child: ExcludeSemantics(excluding: _open, child: menu),
    ),
  );

  bool _onMenu(Offset finger) {
    final overlay = _overlay;
    return MenuStage.of(
          context,
        )?.placeIn(overlay).contains(overlay.globalToLocal(finger)) ??
        false;
  }
}

class _Submenu extends StatefulWidget {
  const _Submenu({
    required this.step,
    required this.row,
    required this.stage,
    required this.overlay,
    required this.open,
    required this.child,
  });
  final Animation<double> step;
  final Rect row;
  final MenuStage? stage;
  final ValueGetter<RenderBox> overlay;
  final bool open;
  final Widget child;

  @override
  State<_Submenu> createState() => _SubmenuState();
}

class _SubmenuState extends State<_Submenu> with TickerProviderStateMixin {
  final _start = MenuStart();
  final _scroll = ScrollController();
  final _glass = GlobalKey();
  bool _still = false;
  Animation<double> _route = kAlwaysCompleteAnimation;
  SubmenuPose? _last;

  late final _give = MenuGive(
    this,
    menu: _box,
    held: () => const Offset(0, -1),
    scrolls: () => _scroll.positions.any(
      (at) => at.hasContentDimensions && at.maxScrollExtent > 0,
    ),
    still: () => _still || !widget.open,
  );

  RenderBox? _box() => switch (_glass.currentContext?.findRenderObject()) {
    final RenderBox box when box.hasSize => box,
    _ => null,
  };

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _still = MediaQuery.disableAnimationsOf(context);
    _route = ModalRoute.of(context)?.animation ?? kAlwaysCompleteAnimation;
  }

  @override
  void dispose() {
    _give.dispose();
    _scroll.dispose();
    super.dispose();
  }

  SubmenuPose _pose(Size size) {
    final whole = Offset.zero & size;
    if (_still) {
      final shown = widget.step.value.clamp(0.0, 1.0) * _route.value;
      return (
        glass: SubmenuStep.grown(
          1,
          row: whole,
          round: MenuLook.round,
          whole: whole,
        ).glass,
        presence: shown,
        words: shown,
      );
    }
    if (widget.stage?.leaves case final ms?) {
      final from = _box()?.localToGlobal(
        Offset.zero,
        ancestor: widget.overlay(),
      );
      final button = widget.stage!.buttonIn(widget.overlay());
      final last = _last;
      final now = SubmenuStep.leaving(
        ms,
        button: button.shift(-(from ?? Offset.zero)),
        whole: last?.glass.outerRect ?? whole,
        held: widget.stage!.held,
      );
      return (
        glass: now.glass,
        presence: now.presence * (last?.presence ?? 1),
        words: now.words * (last?.words ?? 1),
      );
    }
    return _last = SubmenuStep.grown(
      widget.step.value.clamp(0.0, 1.0),
      row: _start.button,
      round: MenuLook.round,
      whole: whole,
    );
  }

  static Matrix4 _onto(Rect from, Rect to) {
    final scale = to.width / from.width;
    return Matrix4.identity()
      ..translateByDouble(to.left, to.top, 0, 1)
      ..scaleByDouble(scale, scale, 1, 1)
      ..translateByDouble(-from.left, -from.top, 0, 1);
  }

  RRect _shape(Size size) {
    final now = _pose(size).glass;
    return _give.rests
        ? now
        : RRect.fromRectAndRadius(
            _give.carry(Offset.zero & size, now.outerRect),
            now.tlRadius,
          );
  }

  @override
  Widget build(BuildContext context) {
    final overlay = widget.overlay();
    final menu =
        widget.stage?.placeIn(overlay) ??
        Rect.fromLTWH(
          widget.row.left - MenuLook.inset,
          widget.row.top,
          widget.row.width + 2 * MenuLook.inset,
          0,
        );
    final padding = MediaQuery.viewPaddingOf(context);
    final motion = Listenable.merge([widget.step, _route, _give.motion]);
    return CustomSingleChildLayout(
      delegate: _Over(
        menu,
        widget.row,
        _start,
        EdgeInsets.only(
          top: math.max(8, padding.top),
          bottom: math.max(
            12,
            math.max(padding.bottom, MediaQuery.viewInsetsOf(context).bottom),
          ),
        ),
      ),
      child: SlideArea(
        child: GrowingGlass.clipped(
          key: _glass,
          motion: motion,
          shape: _shape,
          presence: () => switch (_box()?.size) {
            final size? => _pose(size).presence,
            null => 0,
          },
          child: GlassCarry(
            _give,
            child: AnimatedBuilder(
              animation: motion,
              child: Material(
                type: MaterialType.transparency,
                child: SingleChildScrollView(
                  controller: _scroll,
                  primary: false,
                  physics: const ClampingScrollPhysics(),
                  padding: const EdgeInsets.all(MenuLook.inset),
                  child: widget.child,
                ),
              ),
              builder: (_, child) {
                final size = _box()?.size;
                if (size == null) return Opacity(opacity: 0, child: child);
                final now = _pose(size);
                final leaves = !_still && widget.stage?.leaves != null;
                return Opacity(
                  opacity: now.words,
                  child: Transform(
                    transform: leaves
                        ? _onto(
                            _last?.glass.outerRect ?? Offset.zero & size,
                            now.glass.outerRect,
                          )
                        : Matrix4.identity(),
                    child: child,
                  ),
                );
              },
            ),
          ),
        ),
      ),
    );
  }
}

class _Over extends SingleChildLayoutDelegate {
  const _Over(this.menu, this.row, this.start, this.insets);
  final Rect menu, row;
  final MenuStart start;
  final EdgeInsets insets;

  @override
  BoxConstraints getConstraintsForChild(BoxConstraints constraints) =>
      BoxConstraints.tightFor(
        width: menu.width,
      ).copyWith(maxHeight: constraints.deflate(insets).maxHeight);

  @override
  Offset getPositionForChild(Size size, Size childSize) {
    final top = row.top - MenuLook.inset - SubmenuStep.lifts;
    final lowest = size.height - insets.bottom - childSize.height;
    final place = Offset(
      menu.left,
      top.clamp(insets.top, math.max(insets.top, lowest)),
    );
    start.button = row.shift(-place);
    return place;
  }

  @override
  bool shouldRelayout(_Over old) =>
      menu != old.menu || row != old.row || insets != old.insets;
}
