import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/adding/facts.dart';
import '../../domain/book_facts.dart';
import '../../kit.dart';
import '../../ui/leave_page.dart';
import '../front/parts.dart';
import '../i18n/language.dart';
import 'pieces.dart';
import 'words.dart';

Future<BookFacts?> editFact(
  BuildContext context,
  FactDesk desk,
  BookFact fact,
  BookFacts all,
) => smallSheet<BookFacts>(context, _EditFact(desk, fact, all));

class _EditFact extends StatefulWidget {
  const _EditFact(this.desk, this.fact, this.all);
  final FactDesk desk;
  final BookFact fact;
  final BookFacts all;

  @override
  State<_EditFact> createState() => _EditFactState();
}

class _EditFactState extends State<_EditFact> {
  late final before = factWords(widget.fact.value, '\n');
  late final numberBefore = widget.all.of('number')?.words ?? '';
  late final value = TextEditingController(text: before);
  late final number = TextEditingController(text: numberBefore);
  bool busy = false;
  Retold? problemSaid;
  String? get problem => problemSaid?.call(shownWords);

  String get field => widget.fact.field;
  bool get series => field == 'series';

  @override
  void dispose() {
    value.dispose();
    number.dispose();
    super.dispose();
  }

  Future<void> _save() async {
    if (busy) return;
    final typed = value.text.trim(), numbered = number.text.trim();
    if (field == 'title' && typed.isEmpty) return;
    final changes = {
      if (typed != before.trim()) field: factValue(field, typed),
      if (series && (numbered != numberBefore || typed.isEmpty))
        'number': typed.isEmpty ? null : factValue('number', numbered),
    };
    if (changes.isEmpty) return Navigator.pop(context);
    setState(() {
      busy = true;
      problemSaid = null;
    });
    BookFacts? after;
    final wrong = await problemIn(
      context,
      () async =>
          after = await holdPage(context, () => widget.desk.write(changes)),
    );
    if (!mounted) return;
    if (wrong == null) return leavePage(context, after);
    setState(() {
      busy = false;
      problemSaid = (ReaderStrings w) => w.addingNotSaved(wrong(w));
    });
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            Expanded(
              child: Semantics(
                header: true,
                child: text(
                  factLabel(words, field),
                  PhoneText.heading.size,
                  weight: FontWeight.w700,
                  tracking: -.55,
                ),
              ),
            ),
            Pill(words.commonSave, () => unawaited(_save()), strong: true),
          ],
        ),
        gap(16),
        Field(
          value,
          ready: true,
          lines: switch (field) {
            'title' || 'authors' || 'description' => 6,
            _ => 1,
          },
        ),
        if (series) ...[
          gap(14),
          text(
            words.addingFactBookNumber,
            PhoneText.note.size,
            color: quiet(context),
          ),
          gap(6),
          Field(
            number,
            keyboard: const TextInputType.numberWithOptions(decimal: true),
          ),
        ],
        gap(12),
        if (problem case final said?) ...[SheetProblem(said), gap(10)],
        text(
          switch (widget.all.library) {
            _ when field == 'authors' => words.addingAuthorsLines,
            final library? => words.addingStaysOver(library),
            null => words.addingStays,
          },
          PhoneText.note.size,
          color: quiet(context),
        ),
      ],
    );
  }
}
