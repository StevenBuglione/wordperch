import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/read_share.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../chapter_reading.dart';
import '../i18n/language.dart';
import '../listen_controller.dart';
import '../page_room.dart';
import '../reading_session.dart';
import '../reading_time.dart';
import 'chapter_clock.dart';

class ProgressPopover extends StatefulWidget {
  const ProgressPopover(
    this.r, {
    required this.tv,
    this.player,
    this.dismiss,
    super.key,
  });
  final ReadingSession r;
  final ListenController? player;
  final bool tv;
  final VoidCallback? dismiss;
  @override
  State<ProgressPopover> createState() => _ProgressPopoverState();
}

class _ProgressPopoverState extends State<ProgressPopover> {
  Timer? timer;
  bool shown = true;
  @override
  void initState() {
    super.initState();
    timer = Timer(const Duration(seconds: 3), hide);
  }

  void hide() {
    timer?.cancel();
    setState(() => shown = false);
    widget.dismiss?.call();
  }

  @override
  void dispose() {
    timer?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    if (!shown) return const SizedBox.shrink();
    final r = widget.r, tv = widget.tv, w = context.words;
    final small = !tv && MediaQuery.sizeOf(context).height < 510;
    final time = r.remaining;
    final left = switch (widget.player?.minutesLeft) {
      final minutes? => minutes < 1 ? 1 : minutes,
      null => time.chapter,
    };
    final chapter = readPercent(widget.player?.position ?? r.chapterShare);
    final share = r.bookFraction;
    String duration(int m) => spelledTime(w, m);
    final lines = [
      r.focus && displayOf(context).mobile
          ? chapterClock(w, r)
          : left == null
          ? w.readerChapterLine(chapter)
          : w.readerChapterLineMinutesLeft(left, chapter, left),
      if (share != null)
        time.book == null
            ? w.readerChapterBookShare(readPercent(share))
            : w.readerChapterBookShareTimeLeft(
                readPercent(share),
                duration(time.book!),
              ),
    ];
    Widget part(String line) {
      final values = line.split(' · ');
      return Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          text(values.first, tv ? 26 : 15, bold: true, lines: 1),
          if (values.length > 1) ...[
            gap(tv ? 4 : 2),
            text(
              values.last,
              tv ? 24 : 14,
              color: muted,
              lines: 1,
              phone: PhoneText.note,
            ),
          ],
        ],
      );
    }

    return Padding(
      padding: EdgeInsets.only(bottom: tv ? 24 : 10),
      child: Semantics(
        liveRegion: true,
        container: true,
        child: GestureDetector(
          onTap: hide,
          child: _card(
            context,
            small
                ? Wrap(spacing: 20, children: lines.map(part).toList())
                : Column(
                    mainAxisSize: MainAxisSize.min,
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: tv ? 16 : 8,
                    children: lines.map(part).toList(),
                  ),
          ),
        ),
      ),
    );
  }

  Widget _card(BuildContext context, Widget child) {
    final tv = widget.tv;
    final inner = Padding(
      padding: EdgeInsets.symmetric(
        vertical: tv ? 22 : 12,
        horizontal: tv ? 28 : 16,
      ),
      child: child,
    );
    if (pageMeetsEdges(context)) return GlassSurface(radius: 16, child: inner);
    return DecoratedBox(
      decoration: BoxDecoration(
        color: Tones.of(context) == Tones.paper
            ? Colors.white
            : const Color(0xff242426),
        border: Border.all(color: glass),
        borderRadius: BorderRadius.circular(tv ? 24 : 16),
      ),
      child: inner,
    );
  }
}

class ProgressControls extends StatefulWidget {
  const ProgressControls(this.reader, this.builder, {super.key});
  final ReadingSession reader;
  final Widget Function(VoidCallback toggle, VoidCallback hide) builder;
  @override
  State<ProgressControls> createState() => _ProgressControlsState();
}

class _ProgressControlsState extends State<ProgressControls> {
  bool shown = false;
  void toggle() => setState(() => shown = !shown);
  void hide() {
    if (shown) setState(() => shown = false);
  }

  @override
  Widget build(BuildContext context) => Column(
    mainAxisSize: MainAxisSize.min,
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      shown
          ? ProgressPopover(widget.reader, tv: false, dismiss: hide)
          : const SizedBox.shrink(),
      widget.builder(toggle, hide),
    ],
  );
}
