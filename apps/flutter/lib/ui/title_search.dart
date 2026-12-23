import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'glass_surface.dart';
import 'motion.dart';
import 'press.dart';
import 'riding_title.dart';
import 'tones.dart';
import 'typography.dart';
import 'wp_glyph.dart';

class TitleSearch extends StatelessWidget {
  const TitleSearch({
    required this.title,
    required this.label,
    required this.close,
    required this.open,
    required this.field,
    required this.focus,
    required this.start,
    required this.stop,
    this.enabled = true,
    super.key,
  });
  final Widget title;
  final String label, close;
  final bool open, enabled;
  final TextEditingController field;
  final FocusNode focus;
  final VoidCallback start, stop;

  Widget _button(String name, IconData icon, VoidCallback run) => Press(
    name,
    run,
    SizedBox.square(
      dimension: 48,
      child: Center(child: WpGlyph(icon, size: 21)),
    ),
    grow: false,
  );

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) => TweenAnimationBuilder<double>(
      tween: Tween(end: open ? 1 : 0),
      duration: motion(context, 380),
      curve: const Cubic(.3, .8, .2, 1),
      builder: (context, t, _) => RidingTitle(
        hold: t,
        SizedBox(
          height: 48,
          child: Stack(
            children: [
              if (t < 1)
                PositionedDirectional(
                  start: 0,
                  end: 60,
                  top: 0,
                  bottom: 0,
                  child: Opacity(
                    opacity: (1 - t * 2.4).clamp(0.0, 1.0),
                    child: Align(
                      alignment: AlignmentDirectional.centerStart,
                      child: FittedBox(
                        fit: BoxFit.scaleDown,
                        child: Semantics(header: true, child: title),
                      ),
                    ),
                  ),
                ),
              if (enabled)
                PositionedDirectional(
                  end: 58 * t,
                  top: 0,
                  width: 48 + (box.maxWidth - 106) * t,
                  height: 48,
                  child: GlassSurface(
                    child: Material(
                      type: MaterialType.transparency,
                      child: t == 0
                          ? _button(label, Icons.search, start)
                          : _field(context, t),
                    ),
                  ),
                ),
              if (t > 0)
                PositionedDirectional(
                  end: 0,
                  top: 0,
                  child: Opacity(
                    opacity: t,
                    child: Transform.scale(
                      scale: .5 + .5 * t,
                      child: GlassSurface(
                        child: _button(close, Icons.close, stop),
                      ),
                    ),
                  ),
                ),
            ],
          ),
        ),
      ),
    ),
  );

  Widget _field(BuildContext context, double t) {
    final tone = Tones.of(context);
    return Row(
      children: [
        SizedBox(
          width: 46,
          child: Center(
            child: WpGlyph(Icons.search, size: 20, color: tone.ink),
          ),
        ),
        Expanded(
          child: Opacity(
            opacity: ((t - .4) / .6).clamp(0.0, 1.0),
            child: MediaQuery.withClampedTextScaling(
              maxScaleFactor: 1.4,
              child: TextField(
                controller: field,
                focusNode: focus,
                autocorrect: false,
                textInputAction: TextInputAction.search,
                inputFormatters: [LengthLimitingTextInputFormatter(100)],
                style: type(17, color: tone.ink, tracking: -.2),
                onSubmitted: (_) => focus.unfocus(),
                decoration: InputDecoration(
                  isCollapsed: true,
                  filled: false,
                  border: InputBorder.none,
                  hintText: label,
                  hintStyle: type(17, color: tone.secondary, tracking: -.2),
                ),
              ),
            ),
          ),
        ),
        const SizedBox(width: 14),
      ],
    );
  }
}
