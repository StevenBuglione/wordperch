import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../live/orb.dart';
import '../live/stage.dart';
import '../live/talk.dart';
import 'book_tint.dart';
import 'desk.dart';

class WriteButton extends StatelessWidget {
  const WriteButton(this.desk, this.live, {super.key});
  final ChatDesk desk;
  final LiveTalk? live;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    key: live?.writeButton,
    listenable: live ?? desk.writing,
    builder: (context, _) {
      final ink = Tones.of(context).ink;
      return switch (live) {
        final talk? when talk.active => Press(
          '${liveStatus(context.words, talk)}. ${context.words.composerExpand}',
          talk.expand,
          Center(
            child: BookTint(
              desk.session,
              talk.book?.id,
              (context, tint) => LiveOrb(talk.motion, tint: tint, size: 27),
            ),
          ),
          grow: false,
        ),
        _ => Press(
          context.words.composerWrite,
          () {
            desk.writing.value = true;
            desk.focus.requestFocus();
          },
          Center(child: WpGlyph(Icons.edit_outlined, size: 22, color: ink)),
          grow: false,
        ),
      };
    },
  );
}
