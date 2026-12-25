import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'i18n/language.dart';
import 'tv_typing.dart';

class TvTypeHint {
  TvTypeHint(this.typing, this._over) {
    typing.addListener(_look);
  }
  final TvTyping typing;
  final OverlayState? Function() _over;
  OverlayEntry? _entry;
  EditableTextState? _field;

  void _look() {
    final next = typing.lent ? null : typing.shown;
    if (next == _field) return;
    _field = next;
    WidgetsBinding.instance.addPostFrameCallback((_) => _place());
    WidgetsBinding.instance.scheduleFrame();
  }

  void _place() {
    _entry?.remove();
    _entry = null;
    final field = _field, over = _over();
    if (field == null || !field.mounted || over == null || !over.mounted) {
      return;
    }
    over.insert(
      _entry = OverlayEntry(
        builder: (context) => _Hint(typing, field, over.context),
      ),
    );
  }

  void dispose() {
    typing.removeListener(_look);
    _entry?.remove();
    _entry = null;
    _field = null;
  }
}

class _Hint extends StatelessWidget {
  const _Hint(this.typing, this.field, this.within);
  final TvTyping typing;
  final EditableTextState field;
  final BuildContext within;

  static const _height = 56.0, _apart = 22.0, _edge = 62.0;

  Offset? _spot() {
    if (!field.mounted || !within.mounted) return null;
    final box = field.context.findRenderObject();
    final page = within.findRenderObject();
    if (box is! RenderBox || !box.attached || page is! RenderBox) return null;
    final at = box.localToGlobal(Offset.zero, ancestor: page) & box.size;
    final high = at.bottom < page.size.height / 2;
    return Offset(
      at.left,
      high ? page.size.height - _edge - _height : at.top - _apart - _height,
    );
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: typing,
    builder: (context, _) {
      final spot = _spot(), tones = Tones.of(context);
      if (spot == null || typing.value == null) return const SizedBox.shrink();
      return Positioned(
        left: spot.dx,
        top: spot.dy,
        height: _height,
        child: IgnorePointer(
          child: Material(
            type: MaterialType.transparency,
            child: DecoratedBox(
              decoration: pane(fill: tones.raised, radius: _height / 2),
              child: Padding(
                padding: const EdgeInsets.symmetric(horizontal: 22),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    WpGlyph(
                      Icons.phone_iphone,
                      size: 28,
                      color: tones.secondary,
                    ),
                    const SizedBox(width: 12),
                    Text(
                      context.words.tvTypeOnPhone,
                      maxLines: 1,
                      style: type(24, color: tones.ink),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      );
    },
  );
}
