import 'package:flutter/widgets.dart';

class TopMiddle extends InheritedWidget {
  const TopMiddle(this.width, {required super.child, super.key});
  final double width;

  static const apart = 12.0;

  static double of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<TopMiddle>()?.width ?? 0;

  static double beside(double whole, double middle) =>
      (whole - middle) / 2 - apart;

  @override
  bool updateShouldNotify(TopMiddle old) => old.width != width;
}

class ClearOfMiddle extends StatelessWidget {
  const ClearOfMiddle(this.child, {super.key});
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final middle = TopMiddle.of(context);
    if (middle == 0) return Center(child: child);
    return LayoutBuilder(
      builder: (context, box) => Align(
        alignment: AlignmentDirectional.centerStart,
        child: ConstrainedBox(
          constraints: BoxConstraints(
            maxWidth: TopMiddle.beside(
              box.maxWidth,
              middle,
            ).clamp(0, box.maxWidth),
          ),
          child: child,
        ),
      ),
    );
  }
}
