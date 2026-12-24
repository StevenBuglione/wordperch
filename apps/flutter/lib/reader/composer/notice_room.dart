import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../ui/glass_notice.dart';
import '../../ui/motion.dart';
import '../components.dart';
import 'desk.dart';

void tellAt(
  ChatDesk desk,
  BuildContext context,
  String label, {
  NoticeAction? action,
}) {
  if (!displayOf(context).mobile) return toast(context, label, action: action);
  showGlassNotice(context, label, action: action, foot: desk.notice);
}

class NoticeRoom extends StatefulWidget {
  const NoticeRoom(
    this.desk, {
    required this.taken,
    required this.builder,
    super.key,
  });
  final ChatDesk desk;
  final double taken;
  final Widget Function(BuildContext context, double lift) builder;

  @override
  State<NoticeRoom> createState() => _NoticeRoomState();
}

class _NoticeRoomState extends State<NoticeRoom> {
  double lift = 0;

  @override
  void initState() {
    super.initState();
    widget.desk.notice.addListener(_moved);
  }

  @override
  void dispose() {
    widget.desk.notice.removeListener(_moved);
    super.dispose();
  }

  void _moved() {
    if (!mounted) return;
    final page = context.findRenderObject();
    final stage = Overlay.of(context).context.findRenderObject();
    final foot = widget.desk.notice.value;
    var next = 0.0;
    if (foot > 0 && page is RenderBox && stage is RenderBox && page.hasSize) {
      final bottom = page
          .localToGlobal(Offset(0, page.size.height), ancestor: stage)
          .dy;
      next = math.max(0, foot - (stage.size.height - bottom) - widget.taken);
    }
    if ((next - lift).abs() >= .5) setState(() => lift = next);
  }

  @override
  Widget build(BuildContext context) => TweenAnimationBuilder(
    tween: Tween(end: lift),
    duration: motion(context, 220),
    curve: curve,
    builder: (context, lift, _) => widget.builder(context, lift),
  );
}
