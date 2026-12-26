import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../ui/if_room.dart';
import '../../ui/motion.dart';
import '../display_options.dart';
import 'chapter_ends.dart';
import 'desk.dart';
import 'talk.dart';

class QuietUnder extends StatefulWidget {
  const QuietUnder(
    this.desk,
    this.section, {
    required this.here,
    required this.go,
    super.key,
  });
  final QuietDesk desk;
  final int section;
  final bool here;
  final QuietGo go;

  @override
  State<QuietUnder> createState() => _QuietUnderState();
}

class _QuietUnderState extends State<QuietUnder> {
  bool _fits = false;
  QuietDesk get desk => widget.desk;

  static const _every = Duration(milliseconds: 250);
  Timer? _watch;

  bool get _inView {
    final box = context.findRenderObject();
    final view = Scrollable.maybeOf(context)?.context.findRenderObject();
    if (box is! RenderBox || !box.hasSize || view is! RenderBox) return true;
    final from = box.localToGlobal(Offset.zero, ancestor: view).dy;
    return from >= 0 && from + box.size.height <= view.size.height;
  }

  void _look() {
    if (!mounted) return;
    final may = widget.here && _fits && !desk.told;
    desk.seen(widget.section, on: may && _inView);
    if (may) {
      _watch ??= Timer.periodic(_every, (_) => _look());
    } else {
      _watch?.cancel();
      _watch = null;
    }
  }

  @override
  void didUpdateWidget(QuietUnder old) {
    super.didUpdateWidget(old);
    if (old.here != widget.here) {
      WidgetsBinding.instance.addPostFrameCallback((_) => _look());
    }
  }

  @override
  void dispose() {
    _watch?.cancel();
    if (widget.here) desk.seen(widget.section, on: false);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: desk,
    builder: (context, _) {
      final line = desk.under(widget.section);
      if (line == null) return const SizedBox.shrink();
      final ink = PageTone.of(context, desk.r).palette(context).ink;
      return IfRoom(
        fits: (fits) {
          _fits = fits;
          _look();
        },
        child: TweenAnimationBuilder<double>(
          tween: Tween(begin: 0, end: 1),
          duration: motion(context, 420),
          builder: (_, shown, child) => Opacity(opacity: shown, child: child),
          child: Padding(
            padding: const EdgeInsets.only(top: 30),
            child: QuietTalk(
              desk,
              line,
              desk.r.endedBy(widget.section),
              ink: ink,
              go: widget.go,
            ),
          ),
        ),
      );
    },
  );
}
