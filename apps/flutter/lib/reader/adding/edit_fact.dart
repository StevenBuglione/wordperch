import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/book_facts.dart';
import '../../kit.dart';
import '../front/parts.dart';
import '../i18n/language.dart';
import 'desk.dart';
import 'pieces.dart';
import 'words.dart';

Future<BookFacts?> editFact(
  BuildContext context,
  AddingDesk desk,
  String item,
  BookFact fact,
  BookFacts all,
) => smallSheet<BookFacts>(context, _EditFact(desk, item, fact, all));

class _EditFact extends StatefulWidget {
  const _EditFact(this.desk, this.item, this.fact, this.all);
  final AddingDesk desk;
  final String item;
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
    setState(() => busy = true);
    BookFacts? after;
    final done = await attempt(
      context,
      () async => after = await widget.desk.queue.write(widget.item, changes),
    );
    if (!mounted) return;
    done ? Navigator.pop(context, after) : setState(() => busy = false);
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
        text(
          field == 'authors' ? words.addingAuthorsLines : words.addingStays,
          PhoneText.note.size,
          color: quiet(context),
        ),
      ],
    );
  }
}
