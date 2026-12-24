import 'package:flutter/widgets.dart';

class PageArrived extends Notification {
  const PageArrived({required this.library});
  final bool library;
}

class Arrived extends StatefulWidget {
  const Arrived({required this.child, this.library = false, super.key});
  final bool library;
  final Widget child;

  @override
  State<Arrived> createState() => _ArrivedState();
}

class _ArrivedState extends State<Arrived> {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) PageArrived(library: widget.library).dispatch(context);
    });
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
