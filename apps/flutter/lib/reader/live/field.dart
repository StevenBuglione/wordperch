import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/hint_ink.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';

class LiveField extends StatelessWidget {
  const LiveField(this.typing, this.focus, this.send, {super.key});
  final TextEditingController typing;
  final FocusNode focus;
  final ValueChanged<String> send;
  static const tall = 54.0, seat = 38.0, side = 16.0;

  static Rect orb(double left, double bottom) => Rect.fromLTWH(
    left + (tall - seat) / 2,
    bottom - (tall + seat) / 2,
    seat,
    seat,
  );

  void _send() {
    final words = typing.text.trim();
    if (words.isEmpty) return;
    typing.clear();
    focus.unfocus();
    send(words);
  }

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return GlassSurface(
      radius: tall / 2,
      child: Material(
        type: MaterialType.transparency,
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.end,
          children: [
            Expanded(
              child: TextField(
                controller: typing,
                focusNode: focus,
                minLines: 1,
                maxLines: 5,
                keyboardType: TextInputType.text,
                textInputAction: TextInputAction.send,
                onSubmitted: (_) => _send(),
                onTapOutside: (_) {},
                textCapitalization: TextCapitalization.sentences,
                style: type(17, color: tone.ink),
                cursorColor: tone.accent,
                decoration: InputDecoration(
                  filled: false,
                  isCollapsed: true,
                  contentPadding: const EdgeInsets.fromLTRB(
                    seat + (tall - seat) / 2 + 12,
                    15,
                    8,
                    15,
                  ),
                  border: InputBorder.none,
                  enabledBorder: InputBorder.none,
                  focusedBorder: InputBorder.none,
                  hintText: context.words.composerTypeInstead,
                  hintStyle: type(17, color: hintInk(context)),
                ),
              ),
            ),
            Press(
              context.words.composerSend,
              _send,
              Padding(
                padding: const EdgeInsets.all((tall - 36) / 2),
                child: Container(
                  width: 36,
                  height: 36,
                  alignment: Alignment.center,
                  decoration: BoxDecoration(
                    shape: BoxShape.circle,
                    color: tone.ink,
                  ),
                  child: WpGlyph(
                    Icons.arrow_upward,
                    size: 20,
                    color: tone == Tones.paper
                        ? Colors.white
                        : const Color(0xff101012),
                  ),
                ),
              ),
              grow: false,
            ),
          ],
        ),
      ),
    );
  }
}
