import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/focus_pace.dart';
import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/haptics.dart';
import '../../ui/reader_segments.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'pace_scale.dart';

Future<void> showPaceRuler(
  BuildContext context,
  PaceRuler ruler, {
  bool inPlace = true,
}) {
  final panel = KeyedSubtree(key: GlobalKey(), child: ruler);
  return showGlassPopover<void>(
    context,
    dismiss: context.words.commonClose,
    origin: inPlace
        ? AlignmentDirectional.centerEnd
        : AlignmentDirectional.topEnd,
    width: 514,
    horizontalMargin: 24,
    builder: (_) => panel,
  );
}

class PaceRuler extends StatefulWidget {
  const PaceRuler(this.initial, this.maximum, this.change, {super.key});
  final int initial, maximum;
  final ValueChanged<int> change;

  @override
  State<PaceRuler> createState() => _PaceRulerState();
}

class _PaceRulerState extends State<PaceRuler> {
  late int value = widget.initial;
  late PaceGrade grade = PaceGrade.forSpeed(value);
  final remembered = <PaceGrade, int>{};
  int? preview;
  FocusPace get range => FocusPace(widget.maximum);
  int get current => preview ?? value;

  void _feel(int next) =>
      Haptics.step(next, low: FocusPace.minimum, high: widget.maximum);

  void commit(int next, {PaceGrade? selected}) {
    if (next != current) _feel(next);
    if (next != value) widget.change(next);
    setState(() {
      remembered[grade] = value;
      grade =
          selected ??
          (next < grade.low || next > grade.high
              ? PaceGrade.forSpeed(next)
              : grade);
      value = next;
      preview = null;
    });
  }

  void choose(PaceGrade band) {
    final target = remembered[band] ?? band.entry;
    commit(target.clamp(band.low, range.ceiling(band)), selected: band);
  }

  void scrub(int? next) {
    if (next == preview) return;
    if (next != null && next != current) _feel(next);
    setState(() => preview = next);
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final slower = range.shift(current, -1), faster = range.shift(current, 1);
    final grades = range.grades;
    final bands = ReaderSegments<PaceGrade>(
      values: {
        for (final band in grades)
          band: switch (band) {
            PaceGrade.beginner => words.rsvpBeginner,
            PaceGrade.intermediate => words.rsvpIntermediate,
            PaceGrade.expert => words.rsvpExpert,
          },
      },
      selected: grade,
      choose: choose,
      flat: true,
    );
    final readout = _Readout(
      current,
      slower: slower < current ? () => commit(slower) : null,
      faster: faster > current ? () => commit(faster) : null,
    );
    return LayoutBuilder(
      builder: (context, box) {
        final wide = box.maxWidth >= 460;
        return Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (wide && grades.length > 1)
              Row(
                children: [
                  Expanded(child: bands),
                  gap(6),
                  SizedBox(width: 190, child: readout),
                ],
              )
            else ...[
              if (grades.length > 1) bands,
              readout,
            ],
            Semantics(
              container: true,
              slider: true,
              label: words.readerGesturesPlaybackSpeed,
              value: words.readerWpm(current),
              increasedValue: words.readerWpm(faster),
              decreasedValue: words.readerWpm(slower),
              onIncrease: faster > current ? () => commit(faster) : null,
              onDecrease: slower < current ? () => commit(slower) : null,
              child: PaceScale(
                grade: grade,
                range: range,
                value: current,
                dragging: preview != null,
                preview: scrub,
                release: () {
                  if (preview != null) commit(current, selected: grade);
                },
                commit: (v) => commit(v, selected: grade),
              ),
            ),
          ],
        );
      },
    );
  }
}

class _Readout extends StatelessWidget {
  const _Readout(this.current, {required this.slower, required this.faster});
  final int current;
  final VoidCallback? slower, faster;

  @override
  Widget build(BuildContext context) {
    final words = context.words, ink = Tones.of(context).ink;
    Widget button(String label, IconData icon, VoidCallback? tap) {
      final glyph = SizedBox.square(
        dimension: 44,
        child: Center(
          child: WpGlyph(
            icon,
            size: 22,
            color: ink.withValues(alpha: tap == null ? .30 : 1),
          ),
        ),
      );
      return tap == null ? glyph : Press(label, tap, glyph);
    }

    return Row(
      children: [
        button(words.clientSlower, Icons.remove, slower),
        Expanded(
          child: ExcludeSemantics(
            child: FittedBox(
              fit: BoxFit.scaleDown,
              child: Text(
                words.readerWpm(current),
                style: type(
                  21,
                  weight: FontWeight.w600,
                  color: ink,
                  tracking: -.55,
                ).copyWith(fontFeatures: const [FontFeature.tabularFigures()]),
              ),
            ),
          ),
        ),
        button(words.clientFaster, Icons.add, faster),
      ],
    );
  }
}
