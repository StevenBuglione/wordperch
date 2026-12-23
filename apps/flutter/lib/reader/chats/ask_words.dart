import 'package:cupertino_ui/cupertino_ui.dart'
    show
        CupertinoAlertDialog,
        CupertinoDialogAction,
        CupertinoTextField,
        showCupertinoDialog;
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../i18n/language.dart';

Future<String?> askForWords(
  BuildContext context, {
  required String title,
  required String words,
  required int limit,
  bool replaces = true,
}) => showCupertinoDialog<String>(
  context: context,
  builder: (_) => _AskWords(title, words, limit, replaces),
);

class _AskWords extends StatefulWidget {
  const _AskWords(this.title, this.words, this.limit, this.replaces);
  final String title, words;
  final int limit;
  final bool replaces;

  @override
  State<_AskWords> createState() => _AskWordsState();
}

class _AskWordsState extends State<_AskWords> {
  late final field = TextEditingController(text: widget.words)
    ..selection = TextSelection(
      baseOffset: widget.replaces ? 0 : widget.words.length,
      extentOffset: widget.words.length,
    );

  @override
  void dispose() {
    field.dispose();
    super.dispose();
  }

  void save() {
    final next = field.text.trim();
    Navigator.pop(context, next.isEmpty ? null : next);
  }

  @override
  Widget build(BuildContext context) => CupertinoAlertDialog(
    title: dialogWords(widget.title),
    content: Padding(
      padding: const EdgeInsets.only(top: 14),
      child: CupertinoTextField(
        controller: field,
        autofocus: true,
        maxLength: widget.limit,
        maxLines: 5,
        minLines: 1,
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 11),
        style: type(17, color: Tones.of(context).ink, height: 1.3),
        cursorColor: Tones.of(context).accent,
        decoration: pane(fill: Tones.of(context).control, radius: 12),
        textInputAction: TextInputAction.done,
        onSubmitted: (_) => save(),
      ),
    ),
    actions: [
      CupertinoDialogAction(
        onPressed: () => Navigator.pop(context),
        child: dialogWords(context.words.commonCancel),
      ),
      CupertinoDialogAction(
        isDefaultAction: true,
        onPressed: save,
        child: dialogWords(context.words.commonSave),
      ),
    ],
  );
}
