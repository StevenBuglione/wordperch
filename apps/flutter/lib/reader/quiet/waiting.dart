import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../past_chapter.dart';
import 'desk.dart';
import 'talk.dart';

class QuietWaiting extends StatefulWidget {
  const QuietWaiting(this.desk, this.chapter, {required this.go, super.key});
  final QuietDesk desk;
  final PastChapter chapter;
  final QuietGo go;

  @override
  State<QuietWaiting> createState() => _QuietWaitingState();
}

class _QuietWaitingState extends State<QuietWaiting> {
  static const _here = QuietDesk.lookingBack;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) widget.desk.seen(_here, on: true);
    });
  }

  @override
  void dispose() {
    widget.desk.seen(_here, on: false);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: widget.desk,
    builder: (context, _) => switch (widget.desk.under(_here)) {
      final line? => Padding(
        padding: const EdgeInsets.only(bottom: 26),
        child: QuietTalk(
          widget.desk,
          line,
          widget.chapter.number ?? widget.chapter.filed,
          ink: Tones.of(context).ink,
          go: widget.go,
        ),
      ),
      null => const SizedBox.shrink(),
    },
  );
}
