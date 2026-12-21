import 'package:material_ui/material_ui.dart';

import '../../domain/answer_part.dart';
import '../i18n/language.dart';

class PartRefine extends StatefulWidget {
  const PartRefine(this.part, this.submit, {super.key});
  final AnswerPart part;
  final ValueChanged<String> submit;
  @override
  State<PartRefine> createState() => _PartRefineState();
}

class _PartRefineState extends State<PartRefine> {
  final input = TextEditingController();
  void submit() {
    final value = input.text.trim();
    if (value.length >= 2) widget.submit(value);
  }

  @override
  void dispose() {
    input.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final p = widget.part;
    final suggestions = {
      if ({'chart', 'table'}.contains(p.kind)) 'top 5': w.studyRefineTop,
      if (p.kind == 'glossary') ...{
        'only people': w.studyRefinePeople,
        'only places': w.studyRefinePlaces,
      },
      if ({'chart', 'table', 'glossary'}.contains(p.kind) && p.through != null)
        'only Chapter ${p.through}': w.studyRefineChapter(p.through),
    };
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Wrap(
          spacing: 8,
          children: [
            for (final e in suggestions.entries)
              OutlinedButton(
                onPressed: () => widget.submit(e.key),
                child: Text(e.value),
              ),
          ],
        ),
        Row(
          children: [
            Expanded(
              child: TextField(
                controller: input,
                decoration: InputDecoration(hintText: w.studyRefinePlaceholder),
                onSubmitted: (_) => submit(),
              ),
            ),
            TextButton(onPressed: submit, child: Text(w.studyAsk)),
          ],
        ),
      ],
    );
  }
}
