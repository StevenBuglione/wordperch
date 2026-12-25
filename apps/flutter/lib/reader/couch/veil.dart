import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../i18n/language.dart';
import 'rows.dart';

class CouchVeil extends StatefulWidget {
  const CouchVeil(
    this.title, {
    required this.active,
    required this.child,
    this.closed,
    super.key,
  });
  final String title;
  final bool active;
  final Widget child;
  final VoidCallback? closed;

  @override
  State<CouchVeil> createState() => CouchVeilState();
}

class CouchVeilState extends State<CouchVeil> with WidgetsBindingObserver {
  final _within = FocusNode(
    debugLabel: 'Veil',
    canRequestFocus: false,
    skipTraversal: true,
  );
  bool open = false;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    FocusManager.instance.removeEarlyKeyEventHandler(_key);
    _within.dispose();
    super.dispose();
  }

  @override
  void didUpdateWidget(CouchVeil oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!widget.active) open = false;
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state != AppLifecycleState.hidden || !open) return;
    setState(() => open = false);
    FocusManager.instance.addEarlyKeyEventHandler(_key);
    widget.closed?.call();
  }

  void _entered(bool inside) {
    if (inside && !open) setState(() => open = true);
  }

  KeyEventResult _key(KeyEvent event) {
    if (event is! KeyDownEvent) return KeyEventResult.ignored;
    FocusManager.instance.removeEarlyKeyEventHandler(_key);
    if (open || !_within.hasFocus) return KeyEventResult.ignored;
    if (event.logicalKey == LogicalKeyboardKey.goBack) {
      return KeyEventResult.ignored;
    }
    setState(() => open = true);
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) => Focus(
    focusNode: _within,
    includeSemantics: false,
    onFocusChange: _entered,
    child: Stack(
      fit: StackFit.expand,
      children: [
        ExcludeSemantics(
          excluding: !open,
          child: AnimatedOpacity(
            opacity: open ? 1 : 0,
            duration: open ? motion(context, 180) : Duration.zero,
            child: widget.child,
          ),
        ),
        if (!open)
          CouchNote(
            widget.title,
            context.words.couchVeilHow,
            icon: Icons.visibility_off_outlined,
          ),
      ],
    ),
  );
}
