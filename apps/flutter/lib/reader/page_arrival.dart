import 'package:flutter/widgets.dart';

class PageArrived extends Notification {
  const PageArrived();
}

class Arrived extends StatefulWidget {
  const Arrived({required this.child, super.key});
  final Widget child;

  @override
  State<Arrived> createState() => _ArrivedState();
}

class _ArrivedState extends State<Arrived> {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) const PageArrived().dispatch(context);
    });
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
