import 'dart:async';

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

class FocusKeeper extends StatefulWidget {
  const FocusKeeper({required this.child, super.key});
  final Widget child;

  static final _wanted = <FocusNode>{};
  static FocusNode? _placed;

  static void want(FocusNode node) {
    _wanted.add(node);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!_wanted.contains(node) || node.context == null) return;
      final now = FocusManager.instance.primaryFocus;
      if (now != null && now == _placed && now != node && _beside(now, node)) {
        node.requestFocus();
      }
    });
  }

  static void forget(FocusNode node) {
    _wanted.remove(node);
    if (_placed == node) _placed = null;
  }

  static bool get standing =>
      _placed != null && FocusManager.instance.primaryFocus == _placed;

  static bool place(FocusScopeNode scope) {
    final node = _best(scope);
    node?.requestFocus();
    return node != null;
  }

  static FocusNode? _best(FocusScopeNode scope) {
    final open = scope.traversalDescendants.where(_open).toList();
    if (open.isEmpty) return null;
    open.sort((a, b) {
      final (first, second) = (a.rect.topLeft, b.rect.topLeft);
      final down = first.dy.compareTo(second.dy);
      return down != 0 ? down : first.dx.compareTo(second.dx);
    });
    return open.where(_wanted.contains).firstOrNull ?? open.first;
  }

  static bool _open(FocusNode node) {
    final context = node.context;
    if (context == null || !context.mounted) return false;
    return node.canRequestFocus &&
        !node.skipTraversal &&
        switch (context.findRenderObject()) {
          RenderBox(attached: true, hasSize: true, :final size) =>
            !size.isEmpty,
          RenderSliver(attached: true, :final geometry?) =>
            geometry.scrollExtent > 0,
          _ => false,
        };
  }

  static bool _beside(FocusNode a, FocusNode b) =>
      a.enclosingScope == b.enclosingScope ||
      (b.enclosingScope?.ancestors.contains(a.enclosingScope) ?? false);

  @override
  State<FocusKeeper> createState() => _FocusKeeperState();
}

class _FocusKeeperState extends State<FocusKeeper> {
  bool _asked = false;
  Timer? _again;

  @override
  void initState() {
    super.initState();
    FocusManager.instance.addListener(_changed);
    HardwareKeyboard.instance.addHandler(_pressed);
    _changed();
  }

  @override
  void dispose() {
    _again?.cancel();
    FocusManager.instance.removeListener(_changed);
    HardwareKeyboard.instance.removeHandler(_pressed);
    super.dispose();
  }

  bool _pressed(KeyEvent event) {
    if (event is KeyDownEvent) FocusKeeper._placed = null;
    return false;
  }

  void _changed() {
    if (_asked) return;
    _asked = true;
    WidgetsBinding.instance
      ..addPostFrameCallback((_) {
        _asked = false;
        if (mounted) _place();
      })
      ..ensureVisualUpdate();
  }

  void _place() {
    final now = FocusManager.instance.primaryFocus;
    if (now is! FocusScopeNode || now.context == null) return;
    final node = FocusKeeper._best(now);
    if (node == null) {
      _again ??= Timer(const Duration(milliseconds: 250), () {
        _again = null;
        if (mounted) _changed();
      });
      return;
    }
    FocusKeeper._placed = node;
    node.requestFocus();
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
