import 'dart:math' as math;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'actions.dart';
import 'adaptive.dart';
import 'circle_mark.dart';
import 'glass_surface.dart';
import 'hint_ink.dart';
import 'motion.dart';
import 'press.dart';
import 'riding_title.dart';
import 'small_title.dart';
import 'tones.dart';
import 'top_middle.dart';
import 'top_row.dart';
import 'typography.dart';
import 'unbroken.dart';
import 'worded_end.dart';
import 'wp_glyph.dart';

class TitleSearch extends StatelessWidget {
  const TitleSearch({
    required this.title,
    required this.name,
    required this.label,
    required this.close,
    required this.open,
    required this.field,
    required this.focus,
    required this.start,
    required this.stop,
    required this.fresh,
    required this.freshLabel,
    this.enabled = true,
    this.hint,
    super.key,
  });
  final Widget title;
  final String name, label, close, freshLabel;
  final String? hint;
  final bool open, enabled;
  final TextEditingController field;
  final FocusNode focus;
  final VoidCallback start, stop, fresh;

  Widget _button(String name, IconData icon, VoidCallback run) => Press(
    name,
    run,
    SizedBox.square(
      key: ValueKey(icon),
      dimension: 48,
      child: Center(
        child: Builder(
          builder: (context) =>
              CircleMark(icon, 44, plain: 21, color: Tones.of(context).ink),
        ),
      ),
    ),
    grow: false,
  );

  static const _apart = 10.0, _least = 190.0, _most = 300.0;

  double? _beside(BuildContext context, double width) {
    if (!enabled || hint == null || !displayOf(context).roomy) return null;
    final middle = TopMiddle.of(context);
    final drawn = TextPainter(
      text: TextSpan(
        text: name,
        style: type(PhoneText.page.size, weight: FontWeight.w700),
      ),
      textScaler: MediaQuery.textScalerOf(context),
      textDirection: Directionality.of(context),
    )..layout();
    final named = drawn.width + 24;
    drawn.dispose();
    final free = middle > 0 ? TopMiddle.beside(width, middle) : width - named;
    final room = math.min(free - 48 - _apart, _most);
    return room < _least ? null : room;
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) => switch (_beside(context, box.maxWidth)) {
      final room? => _still(context, room),
      null => _moving(context, box),
    },
  );

  Widget _still(BuildContext context, double room) => SizedBox(
    height: 48,
    child: GlassGroup(
      child: Stack(
        children: [
          PositionedDirectional(
            start: 0,
            end: room + 48 + 2 * _apart,
            top: 0,
            bottom: 0,
            child: Align(
              alignment: AlignmentDirectional.centerStart,
              child: FittedBox(
                fit: BoxFit.scaleDown,
                child: RidingTitle(Semantics(header: true, child: title)),
              ),
            ),
          ),
          Positioned.fill(
            child: PlacedTitle(
              end: room + 48 + 2 * _apart,
              SettledTitle(SmallTitle(name, shrinks: true)),
            ),
          ),
          PositionedDirectional(
            end: 48 + _apart,
            top: 0,
            width: room,
            height: 48,
            child: CallbackShortcuts(
              bindings: {
                const SingleActivator(LogicalKeyboardKey.escape): stop,
              },
              child: Focus(
                canRequestFocus: false,
                skipTraversal: true,
                onFocusChange: (inside) {
                  if (inside && !open) start();
                  if (!inside && open && field.text.isEmpty) stop();
                },
                child: GlassSurface(
                  child: Material(
                    type: MaterialType.transparency,
                    child: _field(context, 1, hint: hint),
                  ),
                ),
              ),
            ),
          ),
          PositionedDirectional(
            end: 0,
            top: 0,
            child: GlassSurface(
              child: _button(freshLabel, Icons.edit_square, fresh),
            ),
          ),
        ],
      ),
    ),
  );

  Widget _moving(BuildContext context, BoxConstraints box) =>
      TweenAnimationBuilder<double>(
        tween: Tween(end: open ? 1 : 0),
        duration: motion(context, 380),
        curve: const Cubic(.3, .8, .2, 1),
        builder: (context, t, _) {
          final beside = enabled ? 116.0 : 60.0;
          final faded = (1 - t * 2.4).clamp(0.0, 1.0);
          return SizedBox(
            height: 48,
            child: GlassGroup(
              child: Stack(
                children: [
                  if (t < 1)
                    PositionedDirectional(
                      start: 0,
                      end: beside,
                      top: 0,
                      bottom: 0,
                      child: Opacity(
                        opacity: faded,
                        child: Align(
                          alignment: AlignmentDirectional.centerStart,
                          child: FittedBox(
                            fit: BoxFit.scaleDown,
                            child: RidingTitle(
                              hold: t,
                              Semantics(header: true, child: title),
                            ),
                          ),
                        ),
                      ),
                    ),
                  if (t < 1)
                    Positioned.fill(
                      child: Opacity(
                        opacity: faded,
                        child: PlacedTitle(
                          end: beside,
                          SettledTitle(
                            hold: t,
                            SmallTitle(name, shrinks: true),
                          ),
                        ),
                      ),
                    ),
                  if (enabled)
                    PositionedDirectional(
                      end: 56,
                      top: 0,
                      width: 48 + (box.maxWidth - 104) * t,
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
                  PositionedDirectional(
                    end: 0,
                    top: 0,
                    child: GlassSurface(
                      child: AnimatedSwitcher(
                        duration: motion(context, 200),
                        child: open
                            ? _button(close, Icons.close, stop)
                            : _button(freshLabel, Icons.edit_square, fresh),
                      ),
                    ),
                  ),
                ],
              ),
            ),
          );
        },
      );

  Widget _field(BuildContext context, double t, {String? hint}) {
    final tone = Tones.of(context), shown = hint ?? label;
    final whole = stacksRows(context);
    final faint = type(17, color: hintInk(context), tracking: -.2);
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
                  hintText: whole ? null : shown,
                  hint: whole
                      ? Unbroken(
                          line: true,
                          child: Text(
                            shown,
                            style: faint,
                            maxLines: 1,
                            softWrap: false,
                          ),
                        )
                      : null,
                  hintMaxLines: 1,
                  hintStyle: faint,
                ),
              ),
            ),
          ),
        ),
        if (hint == null)
          const SizedBox(width: 14)
        else
          ListenableBuilder(
            listenable: field,
            builder: (context, _) => field.text.isEmpty
                ? const SizedBox(width: 14)
                : circle(close, Icons.cancel, stop, flat: true, tint: tone.ink),
          ),
      ],
    );
  }
}
