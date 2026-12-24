import 'dart:ui' as ui;

import 'package:flutter/widgets.dart';

import 'adaptive.dart';
import 'glass_ink.dart';
import 'menu_motion.dart';

abstract interface class MenuSource {
  bool get offers;
  bool get plain;
  Rect placeIn(RenderBox overlay);
  MenuMotion? get menu;
  void become(Animation<double> menu, Future<void> gone, [MenuMotion? motion]);
  ui.Image? face(double ratio);

  static MenuSource? of(BuildContext trigger) {
    final above = trigger.findAncestorStateOfType<BecomesMenu>();
    if (above != null && above.offers) return above;
    final glass = <MenuSource>[], labels = <MenuSource>[];
    void look(Element element) {
      if (glass.isNotEmpty || labels.length > 1) return;
      if (element case StatefulElement(
        state: final MenuSource source,
      ) when source.offers) {
        (source.plain ? labels : glass).add(source);
      } else {
        element.visitChildren(look);
      }
    }

    (trigger as Element).visitChildren(look);
    if (fits(trigger.size) && glass.isNotEmpty) return glass.first;
    return glass.isEmpty && labels.length == 1 ? labels.single : null;
  }

  static bool fits(Size? size) =>
      size != null && size.shortestSide <= 64 && size.longestSide <= 132;
}

mixin BecomesMenu<T extends StatefulWidget> on State<T> implements MenuSource {
  final ink = GlobalKey();
  Animation<double>? becoming;
  MenuMotion? _motion;
  bool _away = false;

  @override
  MenuMotion? get menu => _motion;

  @override
  Rect placeIn(RenderBox overlay) {
    final box = context.findRenderObject()! as RenderBox;
    return MatrixUtils.transformRect(
      box.getTransformTo(overlay),
      Offset.zero & box.size,
    );
  }

  @override
  void become(Animation<double> menu, Future<void> gone, [MenuMotion? motion]) {
    _leave();
    _motion = motion;
    menu.addStatusListener(_returned);
    setState(() => becoming = menu);
    gone.whenComplete(() {
      if (mounted && becoming == menu) setState(_leave);
    }).ignore();
  }

  void _returned(AnimationStatus status) {
    if (status == AnimationStatus.dismissed) setState(_leave);
  }

  void _leave() {
    becoming?.removeStatusListener(_returned);
    becoming = null;
    _motion = null;
  }

  @override
  ui.Image? face(double ratio) => _away
      ? null
      : switch (ink.currentContext?.findRenderObject()) {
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

  @override
  void dispose() {
    _leave();
    super.dispose();
  }

  Widget givingWay(Widget child) {
    final menu = becoming;
    final still = MediaQuery.disableAnimationsOf(context);
    return AnimatedBuilder(
      animation: menu ?? kAlwaysCompleteAnimation,
      child: child,
      builder: (_, child) => Opacity(
        opacity: menu == null
            ? 1
            : still
            ? 1 - menu.value
            : 0,
        child: child,
      ),
    );
  }
}

class MenuLabel extends StatefulWidget {
  const MenuLabel({required this.child, super.key});
  final Widget child;

  @override
  State<MenuLabel> createState() => _MenuLabelState();
}

class _MenuLabelState extends State<MenuLabel> with BecomesMenu {
  @override
  bool get offers => displayOf(context).mobile;

  @override
  bool get plain => true;

  @override
  Widget build(BuildContext context) {
    if (!displayOf(context).mobile) return widget.child;
    if (!MediaQuery.disableAnimationsOf(context)) dropInk.prepare();
    return givingWay(InkSheet(key: ink, child: widget.child));
  }
}
