import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

class ResumeKey extends StatefulWidget {
  const ResumeKey(this.run, {required this.child, super.key});
  final VoidCallback run;
  final Widget child;

  static final _all = <_ResumeKeyState>[];
  static final _play = {
    LogicalKeyboardKey.mediaPlay,
    LogicalKeyboardKey.mediaPlayPause,
  };

  static bool plays(LogicalKeyboardKey key) => _play.contains(key);

  static KeyEventResult handle(KeyEvent event) {
    final now = _all.reversed
        .where((one) => one == _all.first || one.shown)
        .firstOrNull;
    if (now == null || !_play.contains(event.logicalKey)) {
      return KeyEventResult.ignored;
    }
    if (event is KeyDownEvent) now.widget.run();
    return KeyEventResult.handled;
  }

  @override
  State<ResumeKey> createState() => _ResumeKeyState();
}

class _ResumeKeyState extends State<ResumeKey> {
  bool get shown => ModalRoute.of(context)?.isCurrent ?? true;

  @override
  void initState() {
    super.initState();
    ResumeKey._all.add(this);
  }

  @override
  void dispose() {
    ResumeKey._all.remove(this);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
