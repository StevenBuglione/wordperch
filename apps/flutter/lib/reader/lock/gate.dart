import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/app_lock.dart';
import '../../data/reading_settings.dart';
import '../../kit.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import 'lock_screen.dart';
import 'scope.dart';

class AppLockGate extends StatefulWidget {
  const AppLockGate({
    required this.keeper,
    required this.erase,
    required this.app,
    super.key,
  });
  final AppLockKeeper keeper;
  final Future<void> Function() erase;
  final Widget Function(DeviceStyle style) app;

  @override
  State<AppLockGate> createState() => _AppLockGate();
}

class _AppLockGate extends State<AppLockGate> with WidgetsBindingObserver {
  AppLockKeeper get keeper => widget.keeper;
  final _app = GlobalKey(), _navigator = GlobalKey<NavigatorState>();
  DeviceStyle? style;
  Widget? _mounted;
  int _generation = 0;
  bool _entered = false, _covered = true, _erasing = false;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    keeper.addListener(_follow);
    keeper.device.listen(() => unawaited(_settle()));
    unawaited(_start());
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    keeper.removeListener(_follow);
    keeper.device.listen(null);
    keeper.dispose();
    style?.dispose();
    super.dispose();
  }

  Future<void> _start() async {
    final settings = await ReadingSettings.open(null);
    if (!mounted) return;
    setState(() => style = DeviceStyle(settings)..addListener(_restyle));
    await keeper.load();
    await _settle();
  }

  void _restyle() {
    if (mounted) setState(() {});
  }

  void _follow() {
    if (!mounted) return;
    final covered = keeper.covered;
    setState(() {
      if (covered != _covered) {
        _covered = covered;
        _back(covered);
      }
      _entered |= !covered;
    });
  }

  void _back(bool covered) {
    if (!_entered || defaultTargetPlatform != TargetPlatform.android) return;
    var canPop = false;
    void visit(Element element) {
      if (element is StatefulElement && element.state is NavigatorState) {
        canPop = (element.state as NavigatorState).canPop();
      } else {
        element.visitChildren(visit);
      }
    }

    if (!covered) _app.currentContext?.visitChildElements(visit);
    unawaited(SystemNavigator.setFrameworkHandlesBack(canPop));
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    switch (state) {
      case AppLifecycleState.resumed:
        unawaited(_settle());
      case AppLifecycleState.inactive:
        break;
      case AppLifecycleState.hidden ||
          AppLifecycleState.paused ||
          AppLifecycleState.detached:
        keeper.left();
    }
  }

  Future<void> _settle() async {
    if (!keeper.ready) return;
    await keeper.returned();
    for (var frame = 0; frame < 2; frame++) {
      if (!mounted) return;
      WidgetsBinding.instance.scheduleFrame();
      await WidgetsBinding.instance.endOfFrame;
    }
    if (!keeper.on || keeper.state.away) return;
    try {
      await keeper.device.reveal();
    } on Object catch (_) {}
  }

  @override
  Future<bool> didPopRoute() async {
    if (!_covered) return false;
    if (await _navigator.currentState?.maybePop() == true) return true;
    try {
      await keeper.device.leave();
    } on Object catch (_) {}
    return true;
  }

  @override
  Future<bool> didPushRouteInformation(RouteInformation route) async =>
      _covered;

  Future<void> _startOver() async {
    setState(() {
      _erasing = true;
      _mounted = null;
      _entered = false;
    });
    await WidgetsBinding.instance.endOfFrame;
    try {
      await widget.erase();
      final settings = await ReadingSettings.open(null);
      if (!mounted) return;
      final previous = style;
      style = DeviceStyle(settings)..addListener(_restyle);
      _generation++;
      WidgetsBinding.instance.addPostFrameCallback((_) => previous?.dispose());
      await keeper.clear();
    } finally {
      if (mounted) setState(() => _erasing = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final look = style;
    if (look == null) return const ColoredBox(color: base);
    final tones = interfaceTones(context, look);
    unawaited(keeper.paint(tones.canvas.toARGB32()));
    final hidden = _covered || _erasing;
    if (_entered && !_erasing) {
      _mounted ??= KeyedSubtree(
        key: ValueKey(_generation),
        child: AppLockScope(keeper, child: widget.app(look)),
      );
    }
    return Stack(
      textDirection: TextDirection.ltr,
      fit: StackFit.expand,
      children: [
        if (_mounted case final app?)
          ExcludeFocus(
            key: const ValueKey('app'),
            excluding: hidden,
            child: Offstage(
              offstage: hidden,
              child: TickerMode(
                enabled: !hidden,
                child: KeyedSubtree(key: _app, child: app),
              ),
            ),
          ),
        if (hidden)
          keeper.ready
              ? _cover(tones, look)
              : ColoredBox(key: const ValueKey('wait'), color: tones.canvas),
      ],
    );
  }

  Widget _cover(Tones tones, DeviceStyle look) => MaterialApp(
    key: const ValueKey('lock'),
    navigatorKey: _navigator,
    debugShowCheckedModeBanner: false,
    title: 'WordPerch',
    supportedLocales: readerLocales,
    locale: languageLocale(look.language),
    localizationsDelegates: const [
      ReaderStringsDelegate(),
      ...GlobalMaterialLocalizations.delegates,
    ],
    theme: readerTheme(tones, phone: true),
    onNavigationNotification: (_) => true,
    builder: (_, child) => StyleScope(
      look,
      child: AccessibleInterface(ToneScope(tones, child: child!)),
    ),
    home: LockScreen(keeper, _startOver),
  );
}
