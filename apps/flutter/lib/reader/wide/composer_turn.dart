import 'package:flutter/widgets.dart';

class ComposerTurn extends StatelessWidget {
  const ComposerTurn(this.writing, this.frame, {super.key});
  final ValueNotifier<bool>? writing;
  final Widget Function(bool writing) frame;

  @override
  Widget build(BuildContext context) => switch (writing) {
    null => frame(false),
    final turn => ValueListenableBuilder(
      valueListenable: turn,
      builder: (context, writing, _) => frame(writing),
    ),
  };
}
