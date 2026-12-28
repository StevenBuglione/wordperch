import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/adaptive.dart';
import '../ui/reader_slider.dart';
import 'i18n/language.dart';
import 'listening/heard_book.dart';
import 'listening/heard_words.dart';

class ListeningTimeline extends StatefulWidget {
  const ListeningTimeline(
    this.player, {
    super.key,
    required this.height,
    required this.portrait,
    this.middle,
  });
  final String? middle;

  final HeardBook player;
  final double height;
  final bool portrait;

  @override
  State<ListeningTimeline> createState() => _Timeline();
}

class _Timeline extends State<ListeningTimeline> {
  double? preview;

  void change(double value) {
    if (preview == null) {
      widget.player.seek(value);
    } else {
      setState(() => preview = value);
    }
  }

  void finish(double value) {
    if (preview == null) return;
    setState(() => preview = null);
    widget.player.seek(value);
  }

  @override
  Widget build(BuildContext context) {
    final p = widget.player, words = context.words;
    final ink = Tones.of(context).ink;
    final time = p.timeAt(preview);
    if (time == null) return const SizedBox.shrink();
    final clock = type(
      onPhone(context, 13, widget.portrait ? 14.5 : 13),
      weight: FontWeight.w600,
      color: ink.withValues(alpha: preview == null ? .77 : 1),
    ).copyWith(fontFeatures: const [FontFeature.tabularFigures()]);
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        Listener(
          onPointerCancel: (_) {
            if (preview != null) setState(() => preview = null);
          },
          child: TweenAnimationBuilder<double>(
            tween: Tween(end: preview == null ? 7 : 11),
            duration: motion(context, 180),
            curve: curve,
            builder: (context, thickness, child) => SliderTheme(
              data: SliderTheme.of(context).copyWith(
                trackHeight: thickness,
                thumbShape: SliderComponentShape.noThumb,
                overlayShape: widget.portrait
                    ? SliderComponentShape.noOverlay
                    : const RoundSliderOverlayShape(overlayRadius: 15),
                trackShape: const RoundedRectSliderTrackShape(),
              ),
              child: child!,
            ),
            child: SizedBox(
              height: widget.height,
              child: ReaderSlider(
                label: p.inPart(words)
                    ? words.listenPartPosition
                    : words.readerChapterPosition,
                value: time.share,
                semanticFormatterCallback: p.timeLabel,
                onChangeStart: widget.portrait
                    ? (v) => setState(() => preview = v)
                    : null,
                onChangeEnd: widget.portrait ? finish : null,
                onChanged: change,
                activeColor: ink.withValues(alpha: .76),
                inactiveColor: ink.withValues(alpha: .22),
                padding: EdgeInsets.zero,
              ),
            ),
          ),
        ),
        Row(
          mainAxisAlignment: MainAxisAlignment.spaceBetween,
          children: [
            Text(p.clock(time.gone), style: clock),
            if (widget.middle case final middle?)
              Flexible(
                child: Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 10),
                  child: FittedBox(
                    fit: BoxFit.scaleDown,
                    child: Text(
                      middle,
                      style: clock.copyWith(fontWeight: FontWeight.w500),
                    ),
                  ),
                ),
              ),
            Text('−${p.clock(time.left)}', style: clock),
          ],
        ),
      ],
    );
  }
}
