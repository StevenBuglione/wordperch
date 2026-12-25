import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

class ResumeKey extends StatefulWidget {
  const ResumeKey(this.run, {required this.child, super.key});
  final VoidCallback run;
  final Widget child;

  static _ResumeKeyState? _now;
  static final _play = {
    LogicalKeyboardKey.mediaPlay,
    LogicalKeyboardKey.mediaPlayPause,
  };

  static bool plays(LogicalKeyboardKey key) => _play.contains(key);

  static KeyEventResult handle(KeyEvent event) {
    final now = _now;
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
  @override
  void initState() {
    super.initState();
    ResumeKey._now = this;
  }

  @override
  void dispose() {
    if (ResumeKey._now == this) ResumeKey._now = null;
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
