import 'dart:async';

import 'package:flutter/widgets.dart';

import '../data/api/models.g.dart' show Arriving;

class LooksAgain extends StatefulWidget {
  const LooksAgain({
    required this.arriving,
    required this.shown,
    required this.look,
    required this.child,
    super.key,
  });
  final Arriving? arriving;
  final Object? shown;
  final Future<void> Function() look;
  final Widget child;

  static const waits = [3, 10, 20, 40, 80, 120];

  @override
  State<LooksAgain> createState() => _LooksAgain();
}

class _LooksAgain extends State<LooksAgain> {
  late final AppLifecycleListener _life;
  Timer? _timer;
  int _step = 0;
  bool _looking = false, _away = false, _onScreen = true;

  @override
  void initState() {
    super.initState();
    _life = AppLifecycleListener(
      onHide: () {
        _away = true;
        _plan();
      },
      onShow: () {
        _away = false;
        _step = 0;
        _plan();
      },
    );
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _onScreen =
        TickerMode.valuesOf(context).enabled &&
        (ModalRoute.isCurrentOf(context) ?? true);
    _plan();
  }

  @override
  void didUpdateWidget(LooksAgain old) {
    super.didUpdateWidget(old);
    if (widget.arriving != old.arriving || widget.shown != old.shown) {
      _step = 0;
      _timer?.cancel();
      _timer = null;
    }
    _plan();
  }

  @override
  void dispose() {
    _timer?.cancel();
    _life.dispose();
    super.dispose();
  }

  void _plan() {
    if (widget.arriving == null || _away || !_onScreen) {
      _timer?.cancel();
      _timer = null;
      return;
    }
    if (_looking || _timer != null) return;
    _timer = Timer(Duration(seconds: LooksAgain.waits[_step]), _look);
  }

  Future<void> _look() async {
    _timer = null;
    if (_step < LooksAgain.waits.length - 1) _step++;
    _looking = true;
    try {
      await widget.look();
    } finally {
      _looking = false;
      if (mounted) _plan();
    }
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
