import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';

class AnswerWhere extends StatelessWidget {
  const AnswerWhere(
    this.name, {
    required this.onTv,
    required this.choose,
    required this.shown,
    required this.finding,
    required this.chat,
    required this.takeOff,
    super.key,
  });
  final String name;
  final bool onTv, shown, finding;
  final ValueChanged<bool> choose;
  final VoidCallback chat, takeOff;

  static const height = 44.0;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return MediaQuery.withClampedTextScaling(
      maxScaleFactor: 1.3,
      child: Row(
        mainAxisAlignment: MainAxisAlignment.center,
        spacing: 8,
        children: [
          Flexible(
            child: Semantics(
              container: true,
              label: w.withTvAnswerWhere,
              child: GlassSurface(
                child: Padding(
                  padding: const EdgeInsets.all(4),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Flexible(
                        child: _Side(
                          name,
                          w.withTvAnswerOn(name),
                          Icons.tv,
                          chosen: onTv,
                          waits: finding && onTv,
                          run: () => _choose(on: true),
                        ),
                      ),
                      ConstrainedBox(
                        constraints: const BoxConstraints(maxWidth: 170),
                        child: _Side(
                          w.withTvOnlyHere,
                          w.withTvAnswerHere,
                          Icons.lock_outline,
                          chosen: !onTv,
                          run: () => _choose(on: false),
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
          if (shown) ...[
            _key(
              context,
              w.withTvOpenChat,
              Icons.chat_bubble_outline_rounded,
              chat,
            ),
            _key(context, w.withTvTakeOff, Icons.close, takeOff),
          ],
        ],
      ),
    );
  }

  void _choose({required bool on}) {
    if (on == onTv) return;
    Haptics.set();
    choose(on);
  }

  Widget _key(
    BuildContext context,
    String label,
    IconData icon,
    VoidCallback run,
  ) => GlassSurface(
    child: Press(
      label,
      run,
      SizedBox.square(
        dimension: height,
        child: Center(
          child: WpGlyph(icon, size: 19, color: Tones.of(context).ink),
        ),
      ),
      feel: true,
    ),
  );
}

class _Side extends StatelessWidget {
  const _Side(
    this.name,
    this.label,
    this.icon, {
    required this.chosen,
    required this.run,
    this.waits = false,
  });
  final String name, label;
  final IconData icon;
  final bool chosen, waits;
  final VoidCallback run;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final ink = chosen
        ? tones.ink
        : GlassSurface.quiet(context, tones.coverCaption);
    return Semantics(
      selected: chosen,
      child: Press(
        label,
        run,
        AnimatedContainer(
          duration: motion(context, 180),
          height: AnswerWhere.height - 8,
          padding: const EdgeInsets.symmetric(horizontal: 13),
          decoration: ShapeDecoration(
            shape: const StadiumBorder(),
            color: tones.ink.withValues(alpha: chosen ? .14 : 0),
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            spacing: 7,
            children: [
              if (waits)
                SizedBox.square(
                  dimension: 15,
                  child: CircularProgressIndicator(strokeWidth: 2, color: ink),
                )
              else
                WpGlyph(icon, size: 16, color: ink),
              Flexible(
                child: Text(
                  name,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: type(
                    15,
                    weight: chosen ? FontWeight.w600 : FontWeight.w500,
                    color: ink,
                  ),
                ),
              ),
            ],
          ),
        ),
        grow: false,
      ),
    );
  }
}
