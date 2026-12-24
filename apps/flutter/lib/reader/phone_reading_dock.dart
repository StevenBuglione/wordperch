import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'i18n/language.dart';
import 'page_modes.dart';
import 'reading_session.dart';

class PhoneReadingDock extends StatelessWidget {
  const PhoneReadingDock({
    super.key,
    required this.reader,
    required this.active,
    required this.actions,
    required this.choosing,
    required this.toggle,
    required this.dismiss,
    this.progress,
  });

  static const _edge = 5.0, _row = 44.0;
  static const heightWithProgress = 2 * _edge + 2 * _row;

  final ReadingSession reader;
  final String active;
  final List<(String, IconData, ValueChanged<BuildContext>)> actions;
  final bool choosing;
  final VoidCallback toggle, dismiss;
  final Widget? progress;

  @override
  Widget build(BuildContext context) => ConstrainedBox(
    constraints: const BoxConstraints(maxWidth: 330),
    child: GlassSurface(
      radius: UiCorner.menu,
      child: Padding(
        padding: const EdgeInsets.all(_edge),
        child: TweenAnimationBuilder<double>(
          tween: Tween(end: choosing ? 1 : 0),
          duration: motion(context, 250),
          curve: curve,
          builder: (context, t, _) => Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              if (progress case final track?)
                SizedBox(height: _row, child: track),
              if (t > 0)
                SizedBox(
                  height: 48 * t,
                  child: t < .92
                      ? null
                      : IgnorePointer(
                          ignoring: !choosing,
                          child: Opacity(
                            opacity: ((t - .92) / .08).clamp(0.0, 1.0),
                            child: Align(
                              alignment: Alignment.topCenter,
                              child: PageModes(reader, dismiss, embedded: true),
                            ),
                          ),
                        ),
                ),
              _tools(context, t),
            ],
          ),
        ),
      ),
    ),
  );

  Widget _tools(BuildContext context, double t) {
    final tones = Tones.of(context);
    final large = MediaQuery.textScalerOf(context).scale(1) > 1.25;
    Widget action(String name, IconData icon, ValueChanged<BuildContext> run) =>
        Builder(
          builder: (anchor) => Press(
            name,
            () => run(anchor),
            Container(
              height: _row,
              constraints: const BoxConstraints(minWidth: 44),
              padding: const EdgeInsets.symmetric(horizontal: 10),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  if (!large) ...[
                    WpGlyph(icon, size: 20, color: tones.ink),
                    gap(7),
                  ],
                  text(name, 15, weight: FontWeight.w600, lines: 1),
                ],
              ),
            ),
          ),
        );
    return LayoutBuilder(
      builder: (context, box) => FittedBox(
        fit: BoxFit.scaleDown,
        child: ConstrainedBox(
          constraints: BoxConstraints(minWidth: box.maxWidth),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            children: [
              Semantics(
                expanded: choosing,
                value: active,
                child: Press(
                  context.words.clientReadingMode,
                  toggle,
                  Container(
                    height: _row,
                    constraints: const BoxConstraints(minWidth: 84),
                    padding: const EdgeInsets.symmetric(horizontal: 14),
                    decoration: pane(fill: tones.control),
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      mainAxisAlignment: MainAxisAlignment.center,
                      children: [
                        text(active, 15, bold: true, lines: 1),
                        gap(4),
                        RotatedBox(
                          quarterTurns: t > .5 ? 2 : 0,
                          child: WpGlyph(
                            Icons.expand_more,
                            size: 16,
                            color: tones.secondary,
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
              ),
              for (final (name, icon, run) in actions) action(name, icon, run),
            ],
          ),
        ),
      ),
    );
  }
}
