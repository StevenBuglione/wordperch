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
    this.music,
  });

  static const _edge = 5.0, _row = 44.0;
  static const heightWithProgress = 2 * _edge + 2 * _row;

  final ReadingSession reader;
  final String active;
  final List<(String, IconData, ValueChanged<BuildContext>)> actions;
  final bool choosing;
  final VoidCallback toggle, dismiss;
  final Widget? progress, music;
  int get _slots => actions.length + (music == null ? 0 : 1);

  @override
  Widget build(BuildContext context) {
    final large = MediaQuery.textScalerOf(context).scale(1) > 1.25;
    final width = (large ? 120.0 : 90.0) + _slots * 46;
    return ConstrainedBox(
      constraints: BoxConstraints(
        maxWidth: width.clamp(progress == null ? 250 : 300, 390),
      ),
      child: GlassSurface(
        radius: 27,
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
                                child: PageModes(
                                  reader,
                                  dismiss,
                                  embedded: true,
                                ),
                              ),
                            ),
                          ),
                  ),
                _tools(context, large, t),
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget _tools(BuildContext context, bool large, double t) {
    final tones = Tones.of(context);
    return LayoutBuilder(
      builder: (context, box) {
        final available = box.maxWidth;
        final minWidth = 44.0 * (_slots + 1);
        final width = available.clamp(minWidth, double.infinity);
        final closed = (width - _slots * 44).clamp(44.0, large ? 118.0 : 84.0);
        final open = width / (_slots + 1);
        final showLabel = t < .35;
        return FittedBox(
          fit: BoxFit.scaleDown,
          child: SizedBox(
            width: width,
            child: Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                Semantics(
                  expanded: choosing,
                  value: active,
                  child: Press(
                    context.words.clientReadingMode,
                    toggle,
                    Container(
                      width: closed + (open - closed) * t,
                      height: _row,
                      padding: const EdgeInsets.symmetric(horizontal: 7),
                      decoration: pane(
                        fill: tones.control.withValues(
                          alpha: tones.control.a * (1 - t),
                        ),
                      ),
                      child: Row(
                        mainAxisAlignment: MainAxisAlignment.center,
                        children: [
                          if (showLabel) ...[
                            Flexible(
                              child: FittedBox(
                                fit: BoxFit.scaleDown,
                                child: text(active, 15, bold: true, lines: 1),
                              ),
                            ),
                            gap(3),
                          ],
                          WpGlyph(
                            Icons.expand_more,
                            size: 16 + 7 * t,
                            color: Color.lerp(tones.secondary, tones.ink, t),
                          ),
                        ],
                      ),
                    ),
                  ),
                ),
                for (final (name, icon, run) in actions)
                  Builder(
                    builder: (anchor) =>
                        circle(name, icon, () => run(anchor), flat: true),
                  ),
                ?music,
              ],
            ),
          ),
        );
      },
    );
  }
}
