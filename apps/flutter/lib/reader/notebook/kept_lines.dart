import 'package:material_ui/material_ui.dart';

import '../../domain/notebook/journal.dart';
import '../../kit.dart';
import '../i18n/language.dart';

class WrittenForYou extends StatelessWidget {
  const WrittenForYou(
    this.settings, {
    this.align = TextAlign.center,
    super.key,
  });
  final VoidCallback settings;
  final TextAlign align;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final line = w.pagesFirstWritten(w.phoneAiVoice);
    return Press(
      line,
      settings,
      ConstrainedBox(
        constraints: const BoxConstraints(
          minWidth: double.infinity,
          minHeight: 44,
        ),
        child: Align(
          alignment: align == TextAlign.center
              ? Alignment.center
              : AlignmentDirectional.centerStart,
          child: _quiet(context, line, align),
        ),
      ),
      grow: false,
      radius: UiCorner.cell,
    );
  }
}

class NotesResting extends StatelessWidget {
  const NotesResting(this.rest, {super.key});
  final NotesRest rest;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return Padding(
      padding: const EdgeInsets.only(bottom: 26),
      child: _quiet(context, switch (rest) {
        NotesRest.daily => w.pagesRestDaily,
        NotesRest.plan => w.pagesRestPlan,
      }),
    );
  }
}

Widget _quiet(
  BuildContext context,
  String words, [
  TextAlign align = TextAlign.center,
]) => text(
  words,
  15,
  height: 1.38,
  align: align,
  color: Tones.of(context).coverCaption,
);
