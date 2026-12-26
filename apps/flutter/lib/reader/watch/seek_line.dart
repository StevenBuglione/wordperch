import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/reader_slider.dart';
import '../i18n/language.dart';
import 'words.dart';

class SeekLine extends StatefulWidget {
  const SeekLine(this.at, this.length, this.go, {this.holds, super.key});
  final Duration at;
  final Duration? length;
  final ValueChanged<Duration>? go;
  final ValueChanged<bool>? holds;

  @override
  State<SeekLine> createState() => _SeekLineState();
}

class _SeekLineState extends State<SeekLine> {
  double? _drag;

  static const _soft = Color(0xccffffff);

  void _to(double? next) {
    final held = _drag != null;
    setState(() => _drag = next);
    if (held != (next != null)) widget.holds?.call(next != null);
  }

  @override
  Widget build(BuildContext context) {
    final whole = widget.length ?? Duration.zero, go = widget.go;
    final own = whole > Duration.zero
        ? (widget.at.inMilliseconds / whole.inMilliseconds).clamp(0.0, 1.0)
        : 0.0;
    final share = _drag ?? own;
    final at = _drag == null ? widget.at : whole * share;
    final left = whole - at;
    return Column(
      children: [
        SliderTheme(
          data: SliderTheme.of(context).copyWith(
            trackHeight: 6,
            thumbShape: const RoundSliderThumbShape(enabledThumbRadius: 7),
            overlayShape: const RoundSliderOverlayShape(overlayRadius: 18),
          ),
          child: IgnorePointer(
            ignoring: go == null,
            child: Semantics(
              label: context.words.watchPlace,
              child: ReaderSlider(
                value: share,
                activeColor: Colors.white,
                inactiveColor: Colors.white.withValues(alpha: .3),
                padding: const EdgeInsets.symmetric(vertical: 14),
                semanticFormatterCallback: (value) => pauseClock(whole * value),
                onChanged: _to,
                onChangeEnd: (value) {
                  _to(null);
                  go?.call(whole * value);
                },
              ),
            ),
          ),
        ),
        Row(
          mainAxisAlignment: MainAxisAlignment.spaceBetween,
          children: [
            text(pauseClock(at), 13, color: _soft, lines: 1),
            if (whole > Duration.zero)
              text(
                '-${pauseClock(left.isNegative ? Duration.zero : left)}',
                13,
                color: _soft,
                lines: 1,
              ),
          ],
        ),
      ],
    );
  }
}
