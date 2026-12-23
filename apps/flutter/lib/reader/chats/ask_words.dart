import 'package:cupertino_ui/cupertino_ui.dart'
    show
        CupertinoAlertDialog,
        CupertinoDialogAction,
        CupertinoTextField,
        showCupertinoDialog;
import 'package:material_ui/material_ui.dart';

import '../i18n/language.dart';

Future<String?> askForWords(
  BuildContext context, {
  required String title,
  required String words,
  required int limit,
}) => showCupertinoDialog<String>(
  context: context,
  builder: (_) => _AskWords(title, words, limit),
);

class _AskWords extends StatefulWidget {
  const _AskWords(this.title, this.words, this.limit);
  final String title, words;
  final int limit;

  @override
  State<_AskWords> createState() => _AskWordsState();
}

class _AskWordsState extends State<_AskWords> {
  late final field = TextEditingController(text: widget.words)
    ..selection = TextSelection(
      baseOffset: 0,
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
    title: Text(widget.title),
    content: Padding(
      padding: const EdgeInsets.only(top: 14),
      child: CupertinoTextField(
        controller: field,
        autofocus: true,
        maxLength: widget.limit,
        maxLines: null,
        padding: const EdgeInsets.all(10),
        textInputAction: TextInputAction.done,
        onSubmitted: (_) => save(),
      ),
    ),
    actions: [
      CupertinoDialogAction(
        onPressed: () => Navigator.pop(context),
        child: Text(context.words.commonCancel),
      ),
      CupertinoDialogAction(
        isDefaultAction: true,
        onPressed: save,
        child: Text(context.words.commonSave),
      ),
    ],
  );
}
