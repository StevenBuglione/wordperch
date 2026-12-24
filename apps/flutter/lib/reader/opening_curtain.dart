import 'dart:async';

import 'package:flutter/widgets.dart';

import '../data/page_opening.dart';
import 'page_arrival.dart';

class OpeningCurtain extends StatefulWidget {
  const OpeningCurtain(
    this.opening, {
    required this.carriesOn,
    required this.handOver,
    required this.child,
    super.key,
  });
  final PageOpening opening;
  final bool Function() carriesOn;
  final VoidCallback handOver;
  final Widget child;

  static const longest = Duration(seconds: 2);

  @override
  State<OpeningCurtain> createState() => _OpeningCurtainState();
}

class _OpeningCurtainState extends State<OpeningCurtain> {
  final _arrived = Completer<void>();

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) => unawaited(_raise()));
  }

  Future<void> _raise() async {
    final OpeningCurtain(:opening, :handOver, :carriesOn) = widget;
    await _arrived.future.timeout(OpeningCurtain.longest, onTimeout: () {});
    final whole = carriesOn();
    handOver();
    await opening.finish(whole: whole);
  }

  @override
  Widget build(BuildContext context) => NotificationListener<PageArrived>(
    onNotification: (_) {
      if (!_arrived.isCompleted) _arrived.complete();
      return false;
    },
    child: widget.child,
  );
}
