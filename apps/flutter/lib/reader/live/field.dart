import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';

class LiveField extends StatelessWidget {
  const LiveField(this.typing, this.focus, this.send, {super.key});
  final TextEditingController typing;
  final FocusNode focus;
  final ValueChanged<String> send;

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
      radius: 27,
      child: Material(
        type: MaterialType.transparency,
        child: Row(
          children: [
            Expanded(
              child: TextField(
                controller: typing,
                focusNode: focus,
                onSubmitted: (_) => _send(),
                onTapOutside: (_) {},
                textCapitalization: TextCapitalization.sentences,
                style: type(17, color: tone.ink),
                cursorColor: tone.accent,
                decoration: InputDecoration(
                  filled: false,
                  isCollapsed: true,
                  contentPadding: const EdgeInsets.fromLTRB(20, 15, 8, 15),
                  border: InputBorder.none,
                  enabledBorder: InputBorder.none,
                  focusedBorder: InputBorder.none,
                  hintText: context.words.composerTypeInstead,
                  hintStyle: type(17, color: tone.secondary),
                ),
              ),
            ),
            Press(
              context.words.composerSend,
              _send,
              Padding(
                padding: const EdgeInsets.all(7),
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
