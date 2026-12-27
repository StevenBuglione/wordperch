import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/adaptive.dart';
import '../../../ui/faded_glass.dart';
import '../../../ui/haptics.dart';
import '../../../ui/wp_glyph.dart';
import '../../i18n/language.dart';

class PictureTurns extends StatefulWidget {
  const PictureTurns({
    required this.turns,
    required this.turn,
    this.heard = kIsWeb,
    super.key,
  });
  final bool Function(int way) turns;
  final ValueChanged<int> turn;
  final bool heard;

  @override
  State<PictureTurns> createState() => _PictureTurnsState();
}

class _PictureTurnsState extends State<PictureTurns> {
  static const _line = 2.0, _reach = 12.0;
  final _nodes = {
    for (final way in [-1, 1]) way: FocusNode(debugLabel: 'picture $way'),
  };
  int? _focused, _under;

  @override
  void dispose() {
    for (final node in _nodes.values) {
      node.dispose();
    }
    super.dispose();
  }

  void _focus(int way, {required bool on}) {
    final keys =
        FocusManager.instance.highlightMode == FocusHighlightMode.traditional;
    if (!on && _focused != way) return;
    setState(() => _focused = on && keys ? way : null);
  }

  void _point(int way, {required bool on}) {
    if (!on && _under != way) return;
    setState(() => _under = on ? way : null);
  }

  void _turn(int way) {
    final held = _nodes[way]!.hasFocus;
    Haptics.press();
    widget.turn(way);
    if (!held || widget.turns(way)) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && widget.turns(-way)) _nodes[-way]!.requestFocus();
    });
  }

  Widget _button(BuildContext context, int way) {
    final words = context.words;
    final shown = _focused == way || _under == way;
    void turn() => _turn(way);
    return Semantics(
      button: widget.heard,
      label: widget.heard
          ? (way < 0 ? words.liveEarlier : words.liveLater)
          : null,
      onTap: widget.heard ? turn : null,
      child: MouseRegion(
        opaque: shown,
        cursor: SystemMouseCursors.click,
        onEnter: (_) => _point(way, on: true),
        onExit: (_) => _point(way, on: false),
        child: Actions(
          actions: {
            ActivateIntent: CallbackAction<ActivateIntent>(
              onInvoke: (_) {
                turn();
                return null;
              },
            ),
            ButtonActivateIntent: CallbackAction<ButtonActivateIntent>(
              onInvoke: (_) {
                turn();
                return null;
              },
            ),
          },
          child: Focus(
            focusNode: _nodes[way],
            includeSemantics: widget.heard,
            onFocusChange: (on) => _focus(way, on: on),
            child: IgnorePointer(
              ignoring: !shown,
              child: GestureDetector(
                excludeFromSemantics: true,
                behavior: HitTestBehavior.opaque,
                onTap: turn,
                child: Padding(
                  padding: const EdgeInsets.all(_reach),
                  child: FadedGlass.towards(
                    shown ? 1 : 0,
                    duration: motion(context, UiMotion.press),
                    child: ExcludeSemantics(
                      child: DecoratedBox(
                        position: DecorationPosition.foreground,
                        decoration: BoxDecoration(
                          shape: BoxShape.circle,
                          border: _focused == way
                              ? Border.all(
                                  color: Tones.of(context).accent,
                                  width: _line,
                                )
                              : null,
                        ),
                        child: GlassSurface(
                          overArtwork: true,
                          child: SizedBox.square(
                            dimension: UiSize.iconButton,
                            child: Center(
                              child: WpGlyph(
                                way < 0
                                    ? Icons.chevron_left
                                    : Icons.chevron_right,
                                size: 21,
                              ),
                            ),
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) => televisionOf(context)
      ? const SizedBox.shrink()
      : Stack(
          children: [
            for (final way in [-1, 1])
              if (widget.turns(way))
                Align(
                  key: ValueKey(way),
                  alignment: Alignment(way.toDouble(), 0),
                  child: _button(context, way),
                ),
          ],
        );
}
