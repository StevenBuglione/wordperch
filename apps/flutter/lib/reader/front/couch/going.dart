import 'package:flutter/widgets.dart';

class GoesWithScroll extends StatelessWidget {
  const GoesWithScroll({
    required this.child,
    this.from = 260,
    this.over = 420,
    super.key,
  });
  final Widget child;
  final double from, over;

  @override
  Widget build(BuildContext context) {
    final scroll = Scrollable.maybeOf(context, axis: Axis.vertical)?.position;
    return scroll == null
        ? child
        : _Going(_Left(scroll, from, over), child: child);
  }
}

class GoingPart extends StatelessWidget {
  const GoingPart({required this.child, super.key});
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final left = context.dependOnInheritedWidgetOfExactType<_Going>()?.left;
    return left == null ? child : FadeTransition(opacity: left, child: child);
  }
}

class _Going extends InheritedWidget {
  const _Going(this.left, {required super.child});
  final _Left left;

  @override
  bool updateShouldNotify(_Going old) => old.left != left;
}

@immutable
class _Left extends Animation<double> {
  const _Left(this.scroll, this.from, this.over);
  final ScrollPosition scroll;
  final double from, over;

  @override
  double get value =>
      scroll.hasPixels ? (1 - (scroll.pixels - from) / over).clamp(0, 1) : 1;

  @override
  AnimationStatus get status => AnimationStatus.forward;

  @override
  void addListener(VoidCallback listener) => scroll.addListener(listener);

  @override
  void removeListener(VoidCallback listener) => scroll.removeListener(listener);

  @override
  void addStatusListener(AnimationStatusListener listener) {}

  @override
  void removeStatusListener(AnimationStatusListener listener) {}

  @override
  bool operator ==(Object other) =>
      other is _Left &&
      other.scroll == scroll &&
      other.from == from &&
      other.over == over;

  @override
  int get hashCode => Object.hash(scroll, from, over);
}
