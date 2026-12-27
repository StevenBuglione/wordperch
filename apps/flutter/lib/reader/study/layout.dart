import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/whole_label.dart';
import '../components.dart';
import '../i18n/language.dart';
import 'phone_page.dart';
import 'tv_option.dart';

class StudyColumns extends StatelessWidget {
  const StudyColumns(this.main, this.side, {super.key});
  final Widget main, side;
  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final d = displayOf(context);
      final tv = d.couch;
      if (d.portraitTablet) {
        return Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 610),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [main, gap(36), side],
            ),
          ),
        );
      }
      if (box.maxWidth < (tv ? 960 : 718)) {
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [main, gap(24), side],
        );
      }
      return Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Expanded(flex: 6, child: main),
          SizedBox(
            width: d.sidePanels
                ? 56
                : tv
                ? 76
                : 20,
          ),
          Expanded(flex: 5, child: side),
        ],
      );
    },
  );
}

class StudyMotion extends StatelessWidget {
  const StudyMotion(this.child, {this.initialOpacity = 0, super.key});
  final Widget child;
  final double initialOpacity;
  @override
  Widget build(BuildContext context) => TweenAnimationBuilder<double>(
    duration: MediaQuery.disableAnimationsOf(context)
        ? Duration.zero
        : const Duration(milliseconds: 240),
    tween: Tween(
      begin: MediaQuery.disableAnimationsOf(context) ? 1 : 0,
      end: 1,
    ),
    child: child,
    builder: (_, v, child) => Opacity(
      opacity: initialOpacity + (1 - initialOpacity) * v,
      child: Transform.translate(offset: Offset(0, (1 - v) * 9), child: child),
    ),
  );
}

class Options extends StatelessWidget {
  const Options(
    this.labels,
    this.selected,
    this.pick, {
    this.semantics = const {},
    super.key,
  });
  final Map<String, String> labels, semantics;
  final String? selected;
  final ValueChanged<String> pick;
  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    return Wrap(
      spacing: tv ? 14 : 8,
      runSpacing: tv ? 14 : 6,
      children: [
        for (final e in labels.entries)
          if (tv)
            TvStudyOption(
              e.value,
              () {
                if (selected != e.key) pick(e.key);
              },
              label: semantics[e.key],
              selected: selected == e.key,
            )
          else
            ChoiceChip(
              materialTapTargetSize: MaterialTapTargetSize.padded,
              visualDensity: VisualDensity.standard,
              label: FitLine(
                Text(
                  e.value,
                  semanticsLabel: semantics[e.key],
                  style: const TextStyle(fontSize: 15),
                ),
              ),
              selected: selected == e.key,
              showCheckmark: false,
              onSelected: (_) {
                if (selected != e.key) pick(e.key);
              },
            ),
      ],
    );
  }
}

class StudyTrack extends StatelessWidget {
  const StudyTrack(this.position, this.total, this.color, {super.key});
  final int position, total;
  final Color color;
  @override
  Widget build(BuildContext context) => Row(
    spacing: math.min(5.0, 80 / total),
    children: [
      for (var i = 0; i < total; i++)
        Expanded(
          child: AnimatedContainer(
            duration: motion(context, 200),
            height: 3.5,
            decoration: pane(
              fill: i < position
                  ? color
                  : Tones.of(context).ink.withValues(alpha: .2),
            ),
          ),
        ),
    ],
  );
}

class StudyMeter extends StatelessWidget {
  const StudyMeter(this.position, this.total, {super.key});
  final int position, total;
  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    return Row(
      children: [
        Expanded(
          child: studyShowsBook(context) && total <= 10
              ? StudyTrack(position, total, GlassSurface.selection(context))
              : LinearProgressIndicator(
                  value: position / total,
                  minHeight: 5,
                  borderRadius: BorderRadius.circular(4),
                  backgroundColor: tones.surface(context),
                  color: tones.accent,
                ),
        ),
        const SizedBox(width: 14),
        text(
          context.words.studyNOfM(position, total),
          displayOf(context).couch ? 22 : 15,
          color: muted,
        ),
      ],
    );
  }
}
