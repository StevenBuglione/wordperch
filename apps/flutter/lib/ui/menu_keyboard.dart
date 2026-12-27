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

  void _take() {
    if (!mounted || ModalRoute.isCurrentOf(context) != true) return;
    final menu = FocusScope.of(context);
    final now = FocusManager.instance.primaryFocus;
    if (now == null || menu.ancestors.contains(now)) menu.requestFocus();
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
