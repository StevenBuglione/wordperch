import 'package:flutter/widgets.dart';

class MenuKeyboard extends StatefulWidget {
  const MenuKeyboard({required this.child, super.key});
  final Widget child;

  @override
  State<MenuKeyboard> createState() => _MenuKeyboardState();
}

class _MenuKeyboardState extends State<MenuKeyboard> {
  @override
  void initState() {
    super.initState();
    FocusManager.instance.addListener(_take);
    WidgetsBinding.instance.addPostFrameCallback((_) => _take());
  }

  @override
  void dispose() {
    FocusManager.instance.removeListener(_take);
    super.dispose();
  }

  static bool _within(FocusNode node, FocusNode scope) =>
      node == scope || node.ancestors.contains(scope);

  void _take() {
    if (!mounted || ModalRoute.isCurrentOf(context) != true) return;
    final menu = FocusScope.of(context);
    final now = FocusManager.instance.primaryFocus;
    final pages = Navigator.of(context).focusNode;
    final lost = now == null || menu.ancestors.contains(now);
    if (lost || !_within(now, menu) && _within(now, pages)) {
      menu.requestFocus();
    }
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
