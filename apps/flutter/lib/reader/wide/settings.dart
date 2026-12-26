import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../domain/settings_map.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../navigation.dart';
import '../phone_chrome.dart';
import '../settings/pane.dart';
import '../settings/route.dart';
import 'room.dart';
import 'settings_find.dart';
import 'steps.dart';

typedef SettingsStart = ({
  SettingsRow row,
  Widget? page,
  Widget? above,
  ReaderLocation? place,
});

typedef SettingsChoice = Future<void> Function(SettingsRow row);

class WideSettings extends StatefulWidget {
  const WideSettings({
    required this.list,
    required this.page,
    required this.place,
    this.start,
    super.key,
  });
  final Widget Function(SettingsRow? chosen, SettingsChoice choose) list;
  final Widget Function(SettingsRow row) page;
  final ReaderLocation Function(SettingsRow row) place;
  final SettingsStart? start;

  @override
  State<WideSettings> createState() => _WideSettingsState();
}

class _WideSettingsState extends State<WideSettings> {
  static const _first = SettingsRow.account;
  final _pages = GlobalKey<NavigatorState>();
  late final _steps = PageSteps(_moved);
  late SettingsRow _row = widget.start?.row ?? _first;
  Route<dynamic>? _top;
  bool _beside = false, _started = false;
  final _seen = ValueNotifier<Rect?>(null);
  final _search = TextEditingController();
  Timer? _fade;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) setState(() => _started = true);
    });
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _steps.outer = ReaderNavigation.of(context);
  }

  @override
  void dispose() {
    _fade?.cancel();
    _seen.dispose();
    _search.dispose();
    final steps = _steps;
    WidgetsBinding.instance.addPostFrameCallback((_) => steps.close());
    super.dispose();
  }

  void _moved() {
    if (!_steps.open.contains(_top)) {
      _top = null;
      if (!_beside) _row = _first;
    }
    if (_started && mounted) setState(() {});
  }

  bool get _deep =>
      _steps.open.isNotEmpty && !(_beside && _steps.open.last == _top);

  Future<bool> _back() async {
    final before = _steps.open.length;
    await _pages.currentState?.maybePop();
    return mounted && _steps.open.length < before;
  }

  Future<void> _choose(SettingsRow row) async =>
      await (await _turn(row))?.closed;

  Future<({Future<void>? closed})?> _turn(SettingsRow row) async {
    if (_beside) {
      while (_steps.open.isNotEmpty && !(row == _row && !_deep)) {
        if (!await _back()) return null;
      }
      if (row == _row && (_top != null || row == _first)) {
        return (closed: null);
      }
      if (row == _first) {
        setState(() => _row = row);
        _steps.outer?.current(widget.place(row));
        return (closed: null);
      }
    }
    final route = _route(row, still: _beside);
    _top = route;
    _row = row;
    _steps.quiet = _beside ? route : null;
    return (closed: _pages.currentState?.push(route));
  }

  Future<void> _reveal(FoundSetting found) async {
    _fade?.cancel();
    _seen.value = null;
    if (await _turn(found.row) == null || !mounted) return;
    if (found.above case final page?) {
      unawaited(
        _pages.currentState?.push(_detail(page(), found.location, still: true)),
      );
    }
    if (found.setting case final setting?) await _point(setting);
  }

  Future<void> _point(PhoneSetting setting) async {
    for (var tries = 0; tries < 30; tries++) {
      await Future<void>.delayed(const Duration(milliseconds: 80));
      if (!mounted) return;
      final spot = _spot(ValueKey(setting));
      if (spot == null || !spot.mounted) continue;
      final around = context.findRenderObject();
      Rect? place() => switch ((around, spot.findRenderObject())) {
        (final RenderBox all, final RenderBox box) when box.hasSize =>
          box.localToGlobal(Offset.zero, ancestor: all) & box.size,
        _ => null,
      };
      final before = place();
      if (before == null) continue;
      final top = MediaQuery.paddingOf(context).top + 64;
      final end = MediaQuery.sizeOf(context).height - 24;
      if (before.top < top || before.bottom > end) {
        await Scrollable.ensureVisible(
          spot,
          alignment: .3,
          duration: motion(spot, 260),
          curve: Curves.easeOutCubic,
        );
        await WidgetsBinding.instance.endOfFrame;
      }
      if (!mounted || !spot.mounted) return;
      _seen.value = place();
      _fade = Timer(const Duration(milliseconds: 1600), () {
        _seen.value = null;
      });
      return;
    }
  }

  BuildContext? _spot(Key key) {
    Element? found;
    void look(Element one) {
      if (found != null) return;
      if (one.widget.key == key) {
        found = one;
        return;
      }
      one.visitChildren(look);
    }

    _pages.currentContext?.visitChildElements(look);
    return found;
  }

  Route<void> _route(SettingsRow row, {required bool still}) =>
      _detail(widget.page(row), widget.place(row), still: still);

  Route<void> _detail(
    Widget page,
    ReaderLocation? place, {
    required bool still,
  }) => SettingsDetail<void>(
    sheet: false,
    reduced: still || MediaQuery.disableAnimationsOf(context),
    settings: RouteSettings(arguments: place),
    builder: (_) => page,
  );

  List<Route<void>> _starting() {
    final start = widget.start;
    final row = start == null || start.row == _first
        ? null
        : _detail(
            start.page ?? widget.page(start.row),
            widget.place(start.row),
            still: true,
          );
    _top = row;
    _steps.quiet = _beside ? row : null;
    return [
      _detail(
        _Root(list: _listed, page: widget.page(_first)),
        null,
        still: true,
      ),
      ?row,
      if (start?.above case final page?)
        _detail(page, start?.place, still: true),
    ];
  }

  Widget _listed() => widget.list(_beside ? _row : null, _choose);

  Future<void> _leave() async {
    while (_deep) {
      if (!await _back()) return;
    }
    if (mounted) await Navigator.maybePop(context);
  }

  static bool _splits(BuildContext context) =>
      displayOf(context).roomy &&
      MediaQuery.sizeOf(context).width - WideRoom.menuWidth(context) >= 470;

  @override
  Widget build(BuildContext context) {
    _beside = _splits(context);
    return PopScope(
      canPop: !_deep,
      onPopInvokedWithResult: (popped, _) {
        if (popped) return;
        final back = _back();
        _steps.outer?.deferClose(back);
        unawaited(back);
      },
      child: SettingsWays(
        _leave,
        _reveal,
        _search,
        child: Focus(
          canRequestFocus: false,
          skipTraversal: true,
          onKeyEvent: _key,
          child: _laid(context),
        ),
      ),
    );
  }

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    if (!_beside ||
        event is! KeyDownEvent ||
        event.logicalKey != LogicalKeyboardKey.escape ||
        _search.text.isEmpty) {
      return KeyEventResult.ignored;
    }
    _search.clear();
    return KeyEventResult.handled;
  }

  Widget _laid(BuildContext context) {
    final screen = MediaQuery.of(context);
    final status = math.max(screen.padding.top, PhoneChrome.statusOf(context));
    final list = _beside ? WideRoom.menuWidth(context) + WideRoom.inset : 0.0;
    final pane = KeyedSubtree(
      key: const ValueKey('page'),
      child: Semantics(
        container: true,
        child: _pane(context, screen.size.width - list, status),
      ),
    );
    return Stack(
      fit: StackFit.expand,
      children: [
        PositionedDirectional(
          start: list,
          end: 0,
          top: 0,
          bottom: 0,
          child: FocusTraversalOrder(
            order: const NumericFocusOrder(2),
            child: FocusTraversalGroup(child: pane),
          ),
        ),
        if (_beside)
          PositionedDirectional(
            start: WideRoom.inset,
            width: list - WideRoom.inset,
            top: math.max(screen.padding.top, WideRoom.inset),
            bottom: math.max(screen.padding.bottom, WideRoom.inset),
            child: FocusTraversalOrder(
              order: const NumericFocusOrder(1),
              child: FocusTraversalGroup(child: _listed()),
            ),
          ),
        Positioned.fill(child: _Pointer(_seen)),
      ],
    );
  }

  Widget _pane(BuildContext context, double width, double status) {
    final around = MediaQuery.of(context);
    return SettingsPane(
      clock: status,
      beside: _beside,
      top: _top,
      width: width,
      child: MediaQuery(
        data: around.copyWith(
          size: Size(
            displayOf(context).roomy ? math.max(600, width) : width,
            around.size.height,
          ),
          padding: EdgeInsets.only(
            top: status,
            bottom: PhoneChrome.clearanceOf(context),
          ),
        ),
        child: Navigator(
          key: _pages,
          observers: [_steps],
          onGenerateInitialRoutes: (_, _) => _starting(),
        ),
      ),
    );
  }
}

class SettingsWays extends InheritedWidget {
  const SettingsWays(
    this.leave,
    this.reveal,
    this.search, {
    required super.child,
    super.key,
  });
  final Future<void> Function() leave;
  final Future<void> Function(FoundSetting found) reveal;
  final TextEditingController search;

  static TextEditingController searchOf(BuildContext context) =>
      _of(context)!.search;

  static SettingsWays? _of(BuildContext context) =>
      context.getInheritedWidgetOfExactType<SettingsWays>();

  static void out(BuildContext context) =>
      unawaited(_of(context)?.leave() ?? Navigator.maybePop(context));

  static void show(BuildContext context, FoundSetting found) =>
      unawaited(_of(context)?.reveal(found));

  @override
  bool updateShouldNotify(SettingsWays old) => false;
}

class _Pointer extends StatelessWidget {
  const _Pointer(this.seen);
  final ValueListenable<Rect?> seen;

  @override
  Widget build(BuildContext context) => IgnorePointer(
    child: ValueListenableBuilder(
      valueListenable: seen,
      builder: (context, spot, _) => AnimatedSwitcher(
        duration: motion(context, 260),
        layoutBuilder: (now, before) =>
            Stack(fit: StackFit.expand, children: [...before, ?now]),
        child: spot == null
            ? const SizedBox.expand()
            : CustomPaint(
                painter: _Glow(
                  spot.inflate(3),
                  GlassSurface.selection(context),
                ),
              ),
      ),
    ),
  );
}

class _Glow extends CustomPainter {
  const _Glow(this.spot, this.color);
  final Rect spot;
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final shape = RSuperellipse.fromRectAndRadius(
      spot,
      const Radius.circular(20),
    );
    canvas
      ..drawRSuperellipse(shape, Paint()..color = color.withValues(alpha: .14))
      ..drawRSuperellipse(
        shape,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 2.5
          ..color = color,
      );
  }

  @override
  bool shouldRepaint(_Glow old) => old.spot != spot || old.color != color;
}

class _Root extends StatelessWidget implements BroadSettings {
  const _Root({required this.list, required this.page});
  final Widget Function() list;
  final Widget page;

  @override
  bool get broad => switch (page) {
    final BroadSettings page => page.broad,
    _ => false,
  };

  @override
  Widget build(BuildContext context) =>
      SettingsPane.of(context)?.beside ?? false ? page : list();
}
