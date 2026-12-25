import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'bands.dart';
import 'bar.dart';
import 'bump.dart';
import 'keeper.dart';

class CouchFrame extends StatefulWidget {
  const CouchFrame({
    required this.tabs,
    required this.chosen,
    required this.choose,
    required this.account,
    required this.light,
    this.dock,
    this.step,
    super.key,
  });
  final List<CouchTab> tabs;
  final int chosen;
  final ValueChanged<int> choose;
  final Widget account;
  final Widget Function(bool atTop) light;
  final Widget? dock;
  final bool Function()? step;

  static const pageTop = 164.0, dockRoom = 118.0;

  @override
  State<CouchFrame> createState() => CouchFrameState();
}

class CouchFrameState extends State<CouchFrame> {
  final _keys = FocusNode(
    debugLabel: 'TV frame',
    canRequestFocus: false,
    skipTraversal: true,
  );
  final _bar = FocusNode(
    debugLabel: 'Tab bar',
    canRequestFocus: false,
    skipTraversal: true,
  );
  final _dock = FocusNode(
    debugLabel: 'Player',
    canRequestFocus: false,
    skipTraversal: true,
  );
  final _gate = FocusNode(
    debugLabel: 'Pages',
    canRequestFocus: false,
    skipTraversal: true,
  );
  final _nodes = <Object, FocusNode>{};
  final _scopes = <Object, FocusScopeNode>{};
  final _down = <Object, bool>{};
  Timer? _resting, _entering;
  bool _inBar = false;

  static const _rest = Duration(milliseconds: 340);

  Object get _here => widget.tabs[widget.chosen].id;

  FocusNode _node(Object id) =>
      _nodes[id] ??= FocusNode(debugLabel: 'Tab $id')..addListener(_lookAtTabs);

  FocusScopeNode _scope(Object id) =>
      _scopes[id] ??= FocusScopeNode(debugLabel: 'Page $id');

  @override
  void didUpdateWidget(CouchFrame oldWidget) {
    super.didUpdateWidget(oldWidget);
    final before = oldWidget.tabs[oldWidget.chosen].id;
    if (before == _here) return;
    _resting?.cancel();
    final wasInside = _scopes[before]?.hasFocus ?? false;
    if (!wasInside) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) enter();
    });
  }

  @override
  void dispose() {
    _resting?.cancel();
    _entering?.cancel();
    for (final node in [_keys, _bar, _dock, _gate]) {
      node.dispose();
    }
    for (final node in _nodes.values) {
      node.dispose();
    }
    for (final node in _scopes.values) {
      node.dispose();
    }
    super.dispose();
  }

  void _lookAtTabs() {
    _resting?.cancel();
    if (!mounted || FocusKeeper.standing) return;
    final at = widget.tabs.indexWhere(
      (tab) => _nodes[tab.id]?.hasPrimaryFocus ?? false,
    );
    if (at < 0 || at == widget.chosen) return;
    _resting = Timer(_rest, () {
      if (mounted && (_nodes[widget.tabs[at].id]?.hasPrimaryFocus ?? false)) {
        widget.choose(at);
      }
    });
  }

  void _barChanged(bool inside) {
    if (inside && !FocusKeeper.standing) _gate.descendantsAreFocusable = false;
    if (inside != _inBar) setState(() => _inBar = inside);
  }

  void toBar() {
    _entering?.cancel();
    _node(_here).requestFocus();
  }

  void enter() {
    _entering?.cancel();
    _gate.descendantsAreFocusable = true;
    final scope = _scope(_here);
    final known = scope.focusedChild;
    if (known != null && known.context != null && known.canRequestFocus) {
      scope.requestFocus();
      return;
    }
    if (FocusKeeper.place(scope)) return;
    _entering = Timer(const Duration(milliseconds: 90), () {
      if (mounted) enter();
    });
  }

  void _openTab(int index) {
    if (index == widget.chosen) return enter();
    widget.choose(index);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) enter();
    });
  }

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    if (!CouchKeys.moves(event)) return KeyEventResult.ignored;
    _entering?.cancel();
    final key = event.logicalKey;
    final known = CouchKeys.upright(key) || CouchKeys.sideways(key);
    if (_bar.hasFocus) {
      _gate.descendantsAreFocusable = false;
      return known ? _fromBar(key) : KeyEventResult.ignored;
    }
    if (!CouchKeys.upright(key)) {
      return known && _dock.hasFocus
          ? _along(_dock, key)
          : KeyEventResult.ignored;
    }
    if (_dock.hasFocus) {
      if (key == LogicalKeyboardKey.arrowUp) enter();
      return KeyEventResult.handled;
    }
    if (!_gate.hasFocus) return KeyEventResult.ignored;
    return _outOfPage(key);
  }

  KeyEventResult _outOfPage(LogicalKeyboardKey key) {
    final up = key == LogicalKeyboardKey.arrowUp;
    final now = FocusManager.instance.primaryFocus;
    final place = now?.context;
    final banded = place != null && CouchBands.of(place) != null;
    if (!banded &&
        (now?.focusInDirection(
              up ? TraversalDirection.up : TraversalDirection.down,
            ) ??
            false)) {
      return KeyEventResult.handled;
    }
    if (up) {
      toBar();
    } else if (widget.dock != null) {
      _open(_dock).firstOrNull?.requestFocus();
    } else {
      CouchBump.ring(key);
    }
    return KeyEventResult.handled;
  }

  KeyEventResult _fromBar(LogicalKeyboardKey key) {
    if (key == LogicalKeyboardKey.arrowUp) {
      CouchBump.ring(key);
      return KeyEventResult.handled;
    }
    if (key != LogicalKeyboardKey.arrowDown) return _along(_bar, key);
    final at = widget.tabs.indexWhere(
      (tab) => _nodes[tab.id]?.hasPrimaryFocus ?? false,
    );
    _openTab(at < 0 ? widget.chosen : at);
    return KeyEventResult.handled;
  }

  static List<FocusNode> _open(FocusNode group) => [
    for (final node in group.traversalDescendants)
      if (node.canRequestFocus && node.context != null) node,
  ]..sort((a, b) => a.rect.center.dx.compareTo(b.rect.center.dx));

  KeyEventResult _along(FocusNode group, LogicalKeyboardKey key) {
    final open = _open(group);
    final at = open.indexWhere((node) => node.hasPrimaryFocus);
    final next = at + (key == LogicalKeyboardKey.arrowRight ? 1 : -1);
    if (at >= 0 && next >= 0 && next < open.length) {
      open[next].requestFocus();
    } else {
      CouchBump.ring(key);
    }
    return KeyEventResult.handled;
  }

  void _back() {
    if (!_inBar) {
      if (widget.step?.call() ?? false) return;
      return toBar();
    }
    if (widget.chosen == 0) return;
    widget.choose(0);
    _node(widget.tabs.first.id).requestFocus();
  }

  bool _scrolled(ScrollNotification note) {
    if (note.metrics.axis != Axis.vertical || note.depth > 0) return false;
    final down = note.metrics.pixels > 24;
    if ((_down[_here] ?? false) != down) {
      setState(() => _down[_here] = down);
    }
    return false;
  }

  @override
  Widget build(BuildContext context) {
    final tab = widget.tabs[widget.chosen];
    final shown = _inBar || !tab.floats || !(_down[_here] ?? false);
    final still = MediaQuery.disableAnimationsOf(context);
    final time = still ? Duration.zero : const Duration(milliseconds: 260);
    return PopScope(
      canPop: _inBar && widget.chosen == 0,
      onPopInvokedWithResult: (popped, _) {
        if (!popped) _back();
      },
      child: Focus(
        focusNode: _keys,
        includeSemantics: false,
        onKeyEvent: _key,
        child: Stack(
          fit: StackFit.expand,
          children: [
            Positioned.fill(
              child: IgnorePointer(
                child: widget.light(!(_down[_here] ?? false)),
              ),
            ),
            Positioned.fill(
              child: Focus(
                focusNode: _gate,
                includeSemantics: false,
                child: NotificationListener<ScrollNotification>(
                  onNotification: _scrolled,
                  child: _pages(context),
                ),
              ),
            ),
            if (widget.dock case final dock?)
              Positioned(
                left: 0,
                right: 0,
                bottom: 40,
                child: Center(
                  child: ConstrainedBox(
                    constraints: const BoxConstraints(maxWidth: 950),
                    child: Focus(
                      focusNode: _dock,
                      includeSemantics: false,
                      child: dock,
                    ),
                  ),
                ),
              ),
            Positioned(
              left: 0,
              right: 0,
              top: CouchBar.top,
              child: Focus(
                focusNode: _bar,
                includeSemantics: false,
                onFocusChange: _barChanged,
                child: AnimatedSlide(
                  offset: Offset(0, shown ? 0 : -1.8),
                  duration: time,
                  curve: Curves.easeOutCubic,
                  child: CouchBar(
                    tabs: widget.tabs,
                    chosen: widget.chosen,
                    nodes: [for (final tab in widget.tabs) _node(tab.id)],
                    open: _openTab,
                    account: widget.account,
                  ),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _pages(BuildContext context) {
    final media = MediaQuery.of(context);
    final room = media.padding.copyWith(
      top: CouchFrame.pageTop,
      bottom:
          media.padding.bottom +
          (widget.dock == null ? 0 : CouchFrame.dockRoom),
    );
    return MediaQuery(
      data: media.copyWith(padding: room),
      child: IndexedStack(
        index: widget.chosen,
        children: [
          for (final (i, tab) in widget.tabs.indexed)
            KeyedSubtree(
              key: ValueKey(tab.id),
              child: ExcludeFocus(
                excluding: i != widget.chosen,
                child: TickerMode(
                  enabled: i == widget.chosen,
                  child: HeroMode(
                    enabled: i == widget.chosen,
                    child: FocusScope(
                      node: _scope(tab.id),
                      child: CouchOutside(
                        child: tab.floats
                            ? tab.page
                            : SafeArea(child: tab.page),
                      ),
                    ),
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}
