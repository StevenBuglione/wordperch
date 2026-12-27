import 'package:material_ui/material_ui.dart';

import 'live/clear.dart';

class FloatingAction extends StatefulWidget {
  const FloatingAction({
    required this.action,
    required this.page,
    this.maxWidth = double.infinity,
    this.padding = EdgeInsets.zero,
    super.key,
  });
  final Widget? action;
  final Widget Function(BuildContext context, double room) page;
  final double maxWidth;
  final EdgeInsets padding;

  @override
  State<FloatingAction> createState() => _FloatingActionState();
}

class _FloatingActionState extends State<FloatingAction> {
  final room = ValueNotifier<double>(52);

  @override
  void dispose() {
    room.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Stack(
    children: [
      Positioned.fill(
        child: ValueListenableBuilder(
          valueListenable: room,
          builder: (context, tall, _) => widget.page(context, tall),
        ),
      ),
      if (widget.action case final action?)
        Positioned(
          left: 0,
          right: 0,
          bottom: 0,
          child: Padding(
            padding: widget.padding,
            child: Center(
              heightFactor: 1,
              child: ConstrainedBox(
                constraints: BoxConstraints(maxWidth: widget.maxWidth),
                child: SizedBox(
                  width: double.infinity,
                  child: Measured(room, child: action),
                ),
              ),
            ),
          ),
        ),
    ],
  );
}
