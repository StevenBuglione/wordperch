import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/whole_label.dart';
import '../i18n/language.dart';
import 'phone_page.dart';

class StudyColumns extends StatelessWidget {
  const StudyColumns(this.main, this.side, {super.key});
  final Widget main, side;
  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      if (box.maxWidth < 718) {
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [main, gap(24), side],
        );
      }
      return Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Expanded(flex: 6, child: main),
          const SizedBox(width: 20),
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
  Widget _chip(MapEntry<String, String> e) => ChoiceChip(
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
  );

  @override
  Widget build(BuildContext context) => Wrap(
    spacing: 8,
    runSpacing: 6,
    children: [for (final e in labels.entries) _chip(e)],
  );
}

class OptionsRow extends StatefulWidget {
  const OptionsRow(this.options, {required this.edge, super.key});
  final Options options;
  final double edge;

  static bool fits(BuildContext context) {
    final d = displayOf(context);
    return d.mobile &&
        !d.roomy &&
        MediaQuery.textScalerOf(context).scale(16) <= 20;
  }

  @override
  State<OptionsRow> createState() => _OptionsRowState();
}

class _OptionsRowState extends State<OptionsRow> {
  final _chosen = GlobalKey();

  @override
  void initState() {
    super.initState();
    _show();
  }

  @override
  void didUpdateWidget(OptionsRow old) {
    super.didUpdateWidget(old);
    if (old.options.selected != widget.options.selected) _show();
  }

  void _show() => WidgetsBinding.instance.addPostFrameCallback((_) {
    final chip = _chosen.currentContext;
    if (!mounted || chip == null) return;
    final row = Scrollable.of(chip).position;
    unawaited(
      row.ensureVisible(
        chip.findRenderObject()!,
        alignment: .5,
        duration: motion(context, 220),
        curve: Curves.easeOutCubic,
      ),
    );
  });

  @override
  Widget build(BuildContext context) {
    final options = widget.options;
    if (!OptionsRow.fits(context)) return options;
    return LayoutBuilder(
      builder: (context, box) {
        final width = box.maxWidth + 2 * widget.edge;
        return SizedBox(
          height: 48,
          child: OverflowBox(
            minWidth: width,
            maxWidth: width,
            child: SingleChildScrollView(
              scrollDirection: Axis.horizontal,
              padding: EdgeInsets.symmetric(horizontal: widget.edge),
              child: Row(
                spacing: 8,
                children: [
                  for (final e in options.labels.entries)
                    KeyedSubtree(
                      key: e.key == options.selected ? _chosen : null,
                      child: options._chip(e),
                    ),
                ],
              ),
            ),
          ),
        );
      },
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
        text(context.words.studyNOfM(position, total), 15, color: muted),
      ],
    );
  }
}
