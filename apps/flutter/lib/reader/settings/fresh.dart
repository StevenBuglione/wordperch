import 'dart:async';

import 'package:flutter/widgets.dart';

typedef Look = Future<void> Function();

class Freshness {
  final _looks = <Look>{};

  Future<void> pull() => Future.wait([for (final look in _looks) look()]);
}

class FreshScope extends StatefulWidget {
  const FreshScope({
    required this.child,
    this.freshness,
    this.refresh,
    super.key,
  });
  final Freshness? freshness;
  final Look? refresh;
  final Widget child;

  static const pause = Duration(seconds: 30);

  static FreshScopeState? of(BuildContext context) =>
      context.getInheritedWidgetOfExactType<_Fresh>()?.state;

  @override
  State<FreshScope> createState() => FreshScopeState();
}

class FreshScopeState extends State<FreshScope> {
  late final Freshness freshness = widget.freshness ?? Freshness();
  late final AppLifecycleListener _life;
  Timer? _timer;
  bool _looking = false;

  @override
  void initState() {
    super.initState();
    _life = AppLifecycleListener(
      onResume: () {
        unawaited(refresh());
        _start();
      },
      onHide: () => _timer?.cancel(),
    );
    _start();
  }

  @override
  void dispose() {
    _timer?.cancel();
    _life.dispose();
    super.dispose();
  }

  void _start() {
    _timer?.cancel();
    _timer = Timer.periodic(FreshScope.pause, (_) {
      if (ModalRoute.of(context)?.isCurrent ?? true) unawaited(refresh());
    });
  }

  Future<void> refresh() async {
    if (_looking || !mounted) return;
    _looking = true;
    try {
      await (widget.refresh ?? freshness.pull)();
    } finally {
      _looking = false;
    }
  }

  @override
  Widget build(BuildContext context) => _Fresh(this, child: widget.child);
}

class _Fresh extends InheritedWidget {
  const _Fresh(this.state, {required super.child});
  final FreshScopeState state;

  @override
  bool updateShouldNotify(_Fresh old) => state != old.state;
}

mixin KeepsFresh<T extends StatefulWidget> on State<T> {
  Freshness? _freshness;

  Future<void> look();

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final found = FreshScope.of(context)?.freshness;
    if (found == _freshness) return;
    _freshness?._looks.remove(look);
    _freshness = found;
    found?._looks.add(look);
  }

  @override
  void dispose() {
    _freshness?._looks.remove(look);
    super.dispose();
  }
}
