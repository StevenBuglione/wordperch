import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/hint_ink.dart';
import '../composer/desk.dart';
import '../i18n/language.dart';

class AskField extends StatelessWidget {
  const AskField(this.desk, {super.key});
  final ChatDesk desk;

  void _begin() {
    desk.writing.value = true;
    desk.focus.requestFocus();
  }

  @override
  Widget build(BuildContext context) {
    final hint = context.words.composerAskAnything;
    return GlassSurface(
      child: Press(
        hint,
        _begin,
        ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 48),
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 10),
            child: Align(
              alignment: AlignmentDirectional.centerStart,
              heightFactor: 1,
              child: text(
                hint,
                PhoneText.body.size,
                color: hintInk(context),
                tracking: -.2,
              ),
            ),
          ),
        ),
        radius: UiCorner.floating,
        grow: false,
      ),
    );
  }
}
