import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'bands.dart';
import 'bump.dart';
import 'follow.dart';
import 'keeper.dart';
import 'standing.dart';

class CouchPress extends StatefulWidget {
  const CouchPress(
    this.name,
    this.run,
    this.child, {
    this.look = FocusLook.fill,
    this.hold,
    this.focusNode,
    this.focusChanged,
    this.first = false,
    this.grow = true,
    this.radius = 100,
    this.beyond = EdgeInsets.zero,
    super.key,
  });
  final String name;
  final VoidCallback run;
  final VoidCallback? hold;
  final Widget child;
  final FocusLook look;
  final FocusNode? focusNode;
  final ValueChanged<bool>? focusChanged;
  final bool first, grow;
  final double radius;
  final EdgeInsets beyond;

  @override
  State<CouchPress> createState() => _CouchPressState();
}

class _CouchPressState extends State<CouchPress> {
  FocusNode? _own;
  FocusNode? _watched;
  late final _keys = OkKey(run: () => widget.run(), hold: () => widget.hold);
  bool _focused = false;
  Size? _size;

  FocusNode get _node =>
      widget.focusNode ?? (_own ??= FocusNode(debugLabel: widget.name));

  @override
  void initState() {
    super.initState();
    _watch();
  }

  @override
  void didUpdateWidget(CouchPress old) {
    super.didUpdateWidget(old);
    if (_node != _watched) {
      _unwatch();
      _watch();
    }
  }

  void _watch() {
    _watched = _node..addListener(_moved);
    if (widget.first) FocusKeeper.want(_node);
    _focused = _node.hasPrimaryFocus;
  }

  void _unwatch() {
    _watched?.removeListener(_moved);
    if (_watched case final node?) FocusKeeper.forget(node);
  }

  void _moved() {
    final now = _node.hasPrimaryFocus;
    if (!mounted || now == _focused) return;
    final box = context.findRenderObject();
    setState(() {
      _focused = now;
      _size = box is RenderBox && box.hasSize ? box.size : null;
    });
    if (!now) _keys.cancel();
    widget.focusChanged?.call(now);
    if (!now) return;
    WidgetsBinding.instance
      ..addPostFrameCallback((_) {
        if (mounted && _focused) {
          Follow.reveal(context, upright: CouchBand.of(context) == null);
        }
      })
      ..ensureVisualUpdate();
  }

  @override
  void dispose() {
    _keys.cancel();
    _unwatch();
    _own?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final fill = widget.look == FocusLook.fill;
    final lit = _focused && fill;
    return Semantics(
      button: true,
      label: widget.name,
      excludeSemantics: true,
      focusable: true,
      focused: _focused,
      onTap: widget.run,
      onLongPress: widget.hold,
      child: Actions(
        actions: {
          ActivateIntent: CallbackAction<ActivateIntent>(
            onInvoke: (_) {
              widget.run();
              return null;
            },
          ),
        },
        child: Focus(
          focusNode: _node,
          autofocus: widget.first,
          onKeyEvent: (_, event) => _keys.handle(event),
          child: GestureDetector(
            onTap: widget.run,
            onLongPress: widget.hold,
            behavior: HitTestBehavior.opaque,
            child: CouchBump(
              _focused,
              child: Standing(
                _focused,
                child: switch (widget.look) {
                  FocusLook.own => widget.child,
                  FocusLook.lift => Lifted(
                    radius: widget.radius,
                    child: widget.child,
                  ),
                  FocusLook.fill => _filled(context, lit),
                },
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _filled(BuildContext context, bool lit) => AnimatedScale(
    scale: lit && widget.grow ? CouchLook.growth(_size) : 1,
    duration: MediaQuery.disableAnimationsOf(context)
        ? Duration.zero
        : CouchLook.change,
    curve: Curves.easeOutCubic,
    child: Stack(
      clipBehavior: Clip.none,
      fit: StackFit.passthrough,
      children: [
        if (lit)
          Positioned(
            key: const ValueKey('focus-fill'),
            left: -widget.beyond.left,
            top: -widget.beyond.top,
            right: -widget.beyond.right,
            bottom: -widget.beyond.bottom,
            child: DecoratedBox(decoration: CouchLook.filled(widget.radius)),
          ),
        KeyedSubtree(
          key: const ValueKey('focus-face'),
          child: LitInk(lit, child: widget.child),
        ),
        if (lit && FocusRing.wanted(context))
          FocusRing(widget.radius, beyond: widget.beyond),
      ],
    ),
  );
}

class OkKey {
  OkKey({required this.run, required this.hold});
  final VoidCallback run;
  final VoidCallback? Function() hold;

  static const wait = Duration(milliseconds: 520);
  static final keys = {
    LogicalKeyboardKey.select,
    LogicalKeyboardKey.enter,
    LogicalKeyboardKey.numpadEnter,
    LogicalKeyboardKey.gameButtonA,
  };
  Timer? _held;

  void cancel() {
    _held?.cancel();
    _held = null;
  }

  KeyEventResult handle(KeyEvent event) {
    if (event.logicalKey == LogicalKeyboardKey.contextMenu) {
      final menu = hold();
      if (menu == null) return KeyEventResult.ignored;
      if (event is KeyDownEvent) menu();
      return KeyEventResult.handled;
    }
    if (!keys.contains(event.logicalKey)) return KeyEventResult.ignored;
    switch (event) {
      case KeyDownEvent():
        final menu = hold();
        cancel();
        if (menu == null) {
          run();
        } else {
          _held = Timer(wait, () {
            _held = null;
            menu();
          });
        }
      case KeyUpEvent():
        if (_held != null) {
          cancel();
          run();
        }
      default:
    }
    return KeyEventResult.handled;
  }
}
