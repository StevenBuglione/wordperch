import 'dart:async';

import 'package:flutter/widgets.dart';

class PassingRow extends InheritedWidget {
  const PassingRow(Widget child, {super.key}) : super(child: child);

  static const wait = Duration(milliseconds: 110);

  static bool of(BuildContext context) =>
      context.getInheritedWidgetOfExactType<PassingRow>() != null;

  @override
  bool updateShouldNotify(PassingRow old) => false;
}

class CoversOnceStill extends StatefulWidget {
  const CoversOnceStill({
    required this.ready,
    required this.waiting,
    required this.child,
    super.key,
  });
  final bool ready;
  final WidgetBuilder waiting, child;

  @override
  State<CoversOnceStill> createState() => _CoversOnceStillState();
}

class _CoversOnceStillState extends State<CoversOnceStill> {
  late bool _shown = widget.ready || !PassingRow.of(context);
  Timer? _timer;

  @override
  void initState() {
    super.initState();
    if (!_shown) _wait();
  }

  void _wait() => _timer = Timer(PassingRow.wait, () {
    if (Scrollable.recommendDeferredLoadingForContext(context)) return _wait();
    setState(() => _shown = true);
  });

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) =>
      _shown ? widget.child(context) : widget.waiting(context);
}
