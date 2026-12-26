import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../tones.dart';
import 'bands.dart';
import 'glass.dart';
import 'keeper.dart';
import 'menu.dart';

class CouchFrame extends StatefulWidget {
  const CouchFrame({
    required this.tabs,
    required this.chosen,
    required this.choose,
    required this.reader,
    required this.light,
    this.order,
    this.more = const [],
    this.extra,
    this.hint,
    this.learned,
    this.dock,
    this.step,
    this.people,
    super.key,
  });
  final List<CouchTab> tabs;
  final int chosen;
  final ValueChanged<int> choose;
  final Widget reader;
  final List<int>? order;
  final List<({String title, IconData icon, VoidCallback run})> more;
  final Widget? extra;
  final String? hint;
  final VoidCallback? learned;
  final Widget? Function(Object tab, bool atTop) light;
  final Widget? dock;
  final bool Function()? step;
  final Widget Function(FocusNode first, VoidCallback close)? people;

  static const pageTop = 136.0, dockRoom = 118.0;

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
    debugLabel: 'Menu',
    canRequestFocus: false,
    skipTraversal: true,
    descendantsAreFocusable: false,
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
  final _down = <Object, bool>{}, _far = <Object, bool>{};
  Timer? _entering;
  final nameNode = FocusNode(debugLabel: 'Reader');
  final _person = FocusNode(debugLabel: 'Who is reading');
  bool _inBar = false, _opened = false, _asking = false;

  Object get _here => widget.tabs[widget.chosen].id;

  FocusNode _node(Object id) => _nodes[id] ??= FocusNode(debugLabel: 'Tab $id');

  FocusScopeNode _scope(Object id) =>
      _scopes[id] ??= FocusScopeNode(debugLabel: 'Page $id');

  @override
  void didUpdateWidget(CouchFrame oldWidget) {
    super.didUpdateWidget(oldWidget);
    final before = oldWidget.tabs[oldWidget.chosen].id;
    if (before == _here) return;
    final wasInside = _scopes[before]?.hasFocus ?? false;
    if (!wasInside) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) enter();
    });
  }

  @override
  void dispose() {
    _entering?.cancel();
    for (final node in [_keys, _bar, _dock, _gate, nameNode, _person]) {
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

  void _barChanged(bool inside) {
    if (inside && !FocusKeeper.standing) _gate.descendantsAreFocusable = false;
    if (inside == _inBar) return;
    setState(() {
      _inBar = inside;
      _asking &= inside;
      _opened |= inside;
    });
    if (inside) widget.learned?.call();
  }

  void toBar() {
    _entering?.cancel();
    _bar.descendantsAreFocusable = true;
    _node(_here).requestFocus();
  }

  void whoReads() {
    if (widget.people == null) return;
    setState(() => _asking = true);
    _bar.descendantsAreFocusable = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && _asking) _person.requestFocus();
    });
  }

  void _backToMenu() {
    setState(() => _asking = false);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && _inBar) nameNode.requestFocus();
    });
  }

  void enter() {
    _entering?.cancel();
    _bar.descendantsAreFocusable = false;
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
      if (!known) return KeyEventResult.ignored;
      if (_dock.hasFocus) return _along(_dock, key);
      return _gate.hasFocus && key == _towardMenu
          ? _leftOfPage(event)
          : KeyEventResult.ignored;
    }
    if (_dock.hasFocus) {
      if (key == LogicalKeyboardKey.arrowUp) enter();
      return KeyEventResult.handled;
    }
    if (!_gate.hasFocus) return KeyEventResult.ignored;
    return _outOfPage(key, held: event is KeyRepeatEvent);
  }

  LogicalKeyboardKey get _towardMenu =>
      Directionality.of(context) == TextDirection.rtl
      ? LogicalKeyboardKey.arrowRight
      : LogicalKeyboardKey.arrowLeft;

  KeyEventResult _leftOfPage(KeyEvent event) {
    final now = FocusManager.instance.primaryFocus;
    final place = now?.context;
    final banded = place != null && CouchBands.of(place) != null;
    if (!banded && (now?.focusInDirection(TraversalDirection.left) ?? false)) {
      return KeyEventResult.handled;
    }
    if (event is KeyDownEvent) toBar();
    return KeyEventResult.handled;
  }

  KeyEventResult _outOfPage(LogicalKeyboardKey key, {required bool held}) {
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
      if (!held) toBar();
    } else if (widget.dock != null) {
      _open(_dock).firstOrNull?.requestFocus();
    }
    return KeyEventResult.handled;
  }

  KeyEventResult _fromBar(LogicalKeyboardKey key) {
    if (CouchKeys.sideways(key)) {
      if (key != _towardMenu) enter();
      return KeyEventResult.handled;
    }
    final open = [
      for (final node in _bar.traversalDescendants)
        if (node.canRequestFocus && node.context != null) node,
    ]..sort((a, b) => a.rect.center.dy.compareTo(b.rect.center.dy));
    final at = open.indexWhere((node) => node.hasPrimaryFocus);
    final next = at + (key == LogicalKeyboardKey.arrowDown ? 1 : -1);
    if (at >= 0 && next >= 0 && next < open.length) open[next].requestFocus();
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
    }
    return KeyEventResult.handled;
  }

  void _back() {
    if (_asking) return _backToMenu();
    if (_inBar || (widget.step?.call() ?? false)) return;
    toBar();
  }

  bool _scrolled(ScrollNotification note) {
    if (note.metrics.axis != Axis.vertical || note.depth > 0) return false;
    final down = note.metrics.pixels > 24;
    final far = note.metrics.pixels > 420;
    if ((_down[_here] ?? false) != down || (_far[_here] ?? false) != far) {
      setState(() {
        _down[_here] = down;
        _far[_here] = far;
      });
    }
    return false;
  }

  @override
  Widget build(BuildContext context) {
    final tab = widget.tabs[widget.chosen];
    final atTop = !(_down[_here] ?? false);
    final shown = !_inBar && (!tab.floats || atTop);
    final near = !(_far[_here] ?? false);
    final light = widget.light(_here, near);
    final still = MediaQuery.disableAnimationsOf(context);
    final time = still ? Duration.zero : const Duration(milliseconds: 260);
    return PopScope(
      canPop: _inBar && !_asking,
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
              child: IgnorePointer(child: light ?? const _FlatGround()),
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
            PositionedDirectional(
              start: 38,
              top: CouchLabel.top,
              child: IgnorePointer(
                child: AnimatedOpacity(
                  opacity: shown ? 1 : 0,
                  duration: time,
                  child: AnimatedSlide(
                    offset: Offset(0, shown || _inBar ? 0 : -1.4),
                    duration: time,
                    curve: Curves.easeOutCubic,
                    child: FlatGlass(
                      light == null || !near,
                      child: CouchLabel(
                        tab.title,
                        tab.icon,
                        hint: widget.chosen == 0 && !_opened
                            ? widget.hint
                            : null,
                      ),
                    ),
                  ),
                ),
              ),
            ),
            PositionedDirectional(
              start: CouchMenu.inset,
              top: CouchMenu.inset,
              child: Focus(
                focusNode: _bar,
                includeSemantics: false,
                onFocusChange: _barChanged,
                child: MenuDoor(
                  open: _inBar,
                  child: FlatGlass(
                    light == null || !near,
                    child: _menu(context),
                  ),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _menu(BuildContext context) => ConstrainedBox(
    constraints: BoxConstraints(
      maxHeight: MediaQuery.sizeOf(context).height - CouchMenu.inset * 2,
    ),
    child: FittedBox(
      fit: BoxFit.scaleDown,
      alignment: Alignment.topLeft,
      child: _asking && widget.people != null
          ? widget.people!(_person, enter)
          : CouchMenu(
              reader: widget.reader,
              extra: widget.extra,
              doors: [
                for (final i
                    in widget.order ??
                        List.generate(widget.tabs.length, (i) => i))
                  (
                    title: widget.tabs[i].title,
                    icon: widget.tabs[i].icon,
                    here: i == widget.chosen,
                    node: _node(widget.tabs[i].id),
                    open: () => _openTab(i),
                  ),
                for (final (:title, :icon, :run) in widget.more)
                  (
                    title: title,
                    icon: icon,
                    here: false,
                    node: _node(title),
                    open: run,
                  ),
              ],
            ),
    ),
  );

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
                        child: FlatGlass(
                          widget.light(tab.id, true) == null,
                          child: tab.floats
                              ? tab.page
                              : SafeArea(child: tab.page),
                        ),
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

class _FlatGround extends StatelessWidget {
  const _FlatGround();

  @override
  Widget build(BuildContext context) =>
      ColoredBox(color: Tones.of(context).canvas);
}
