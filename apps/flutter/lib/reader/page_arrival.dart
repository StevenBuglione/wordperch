import 'package:flutter/widgets.dart';

class PageArrived extends Notification {
  const PageArrived({required this.home});
  final bool home;
}

class Arrived extends StatefulWidget {
  const Arrived({required this.child, this.home = false, super.key});
  final bool home;
  final Widget child;

  @override
  State<Arrived> createState() => _ArrivedState();
}

class _ArrivedState extends State<Arrived> {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) PageArrived(home: widget.home).dispatch(context);
    });
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
