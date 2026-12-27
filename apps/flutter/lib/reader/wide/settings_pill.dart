import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/worded_end.dart';
import '../server/settings_list.dart';

bool keyFocused(BuildContext context) =>
    (Focus.maybeOf(context)?.hasPrimaryFocus ?? false) &&
    FocusManager.instance.highlightMode == FocusHighlightMode.traditional;

class PillLook extends StatelessWidget {
  const PillLook(
    this.words, {
    this.main = false,
    this.danger = false,
    super.key,
  });
  final String words;
  final bool main, danger;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final fill = main ? tones.accent : tones.ink.withValues(alpha: .1);
    return Container(
      constraints: const BoxConstraints(minHeight: 36),
      padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 6),
      decoration: BoxDecoration(
        color: fill,
        borderRadius: BorderRadius.circular(18),
        border: tones == Tones.contrast
            ? Border.all(color: tones.ink.withValues(alpha: .6))
            : null,
      ),
      child: Center(
        widthFactor: 1,
        heightFactor: 1,
        child: Text(
          words,
          textAlign: TextAlign.center,
          style: type(
            15,
            weight: FontWeight.w600,
            tracking: -.2,
            color: danger
                ? tones.danger
                : !main
                ? tones.ink
                : tones.accent.computeLuminance() > .3
                ? const Color(0xff051320)
                : Colors.white,
          ),
        ),
      ),
    );
  }
}

class PillButton extends StatelessWidget {
  const PillButton(
    this.words,
    this.run, {
    this.main = false,
    this.danger = false,
    super.key,
  });
  final String words;
  final VoidCallback? run;
  final bool main, danger;

  @override
  Widget build(BuildContext context) {
    final shown = ConstrainedBox(
      constraints: const BoxConstraints(minHeight: 44),
      child: Center(
        widthFactor: 1,
        heightFactor: 1,
        child: PillLook(words, main: main, danger: danger),
      ),
    );
    return switch (run) {
      final act? when main => Press(
        words,
        act,
        Builder(
          builder: (context) => DecoratedBox(
            position: DecorationPosition.foreground,
            decoration: BoxDecoration(
              borderRadius: BorderRadius.circular(22),
              border: keyFocused(context)
                  ? Border.all(color: Tones.of(context).ink, width: 2.5)
                  : null,
            ),
            child: shown,
          ),
        ),
        radius: 22,
        solidFocus: true,
      ),
      final act? => Press(words, act, shown, radius: 22),
      null => Semantics(
        button: true,
        enabled: false,
        label: words,
        excludeSemantics: true,
        child: Opacity(opacity: .45, child: shown),
      ),
    };
  }
}

class PillLine extends StatelessWidget {
  const PillLine(
    this.title,
    this.words,
    this.open, {
    required this.leading,
    this.detail,
    this.danger = false,
    super.key,
  });
  final String title, words;
  final String? detail;
  final Widget leading;
  final VoidCallback open;
  final bool danger;

  static const _least = 260.0;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, room) {
      final pill = ExcludeSemantics(child: PillLook(words, danger: danger));
      final least = MediaQuery.textScalerOf(context).scale(17) / 17 * _least;
      return SettingsLine(
        title,
        detail: detail,
        leading: leading,
        trailing: room.maxWidth < least ? _PillBelow(pill) : pill,
        open: open,
      );
    },
  );
}

class _PillBelow extends StatelessWidget implements WordedEnd {
  const _PillBelow(this.pill);
  final Widget pill;

  @override
  Widget build(BuildContext context) => pill;
}

class PillsBeside extends StatelessWidget {
  const PillsBeside({
    required this.abreast,
    required this.pills,
    required this.child,
    super.key,
  });
  final bool abreast;
  final List<Widget> pills;
  final Widget child;

  static const _least = 620.0;

  static bool fit(BuildContext context, BoxConstraints box) =>
      box.maxWidth >= MediaQuery.textScalerOf(context).scale(17) / 17 * _least;

  @override
  Widget build(BuildContext context) {
    if (pills.isEmpty) return child;
    if (abreast) {
      return Row(
        spacing: 20,
        children: [
          Expanded(child: child),
          Row(mainAxisSize: MainAxisSize.min, spacing: 8, children: pills),
        ],
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 8,
      children: [
        child,
        Wrap(alignment: WrapAlignment.end, spacing: 8, children: pills),
      ],
    );
  }
}
