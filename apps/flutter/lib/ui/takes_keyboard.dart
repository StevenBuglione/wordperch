import 'package:material_ui/material_ui.dart';

class TakesKeyboard extends StatefulWidget {
  const TakesKeyboard({required this.ready, required this.builder, super.key});
  final bool ready;
  final Widget Function(FocusNode focus) builder;

  @override
  State<TakesKeyboard> createState() => _TakesKeyboardState();
}

class _TakesKeyboardState extends State<TakesKeyboard> {
  final focus = FocusNode();

  @override
  void initState() {
    super.initState();
    if (widget.ready) _take();
  }

  @override
  void didUpdateWidget(TakesKeyboard old) {
    super.didUpdateWidget(old);
    if (widget.ready && !old.ready) _take();
  }

  void _take() => WidgetsBinding.instance.addPostFrameCallback((_) {
    if (mounted) focus.requestFocus();
  });

  @override
  void dispose() {
    focus.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => widget.builder(focus);
}
