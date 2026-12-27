import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/browse.dart';
import '../../domain/shelf_draft.dart';
import '../../kit.dart';
import '../../ui/whole_label.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'shelf_words.dart';

class SmartRules extends StatelessWidget {
  const SmartRules(
    this.draft,
    this.changed,
    this.browse,
    this.libraries,
    this.wpm, {
    super.key,
  });
  final ShelfDraft draft;
  final VoidCallback changed;
  final Browse browse;
  final Map<String, String> libraries;
  final int wpm;
  Widget options(String title, String field, Map<String, String> choices) {
    final picked = draft.selected[field]!;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        gap(20),
        Text(title),
        gap(6),
        Wrap(
          spacing: 8,
          runSpacing: 6,
          children: [
            for (final entry in choices.entries)
              FilterChip(
                label: FitLine(Text(entry.value)),
                selected: picked.contains(entry.key),
                onSelected: (v) {
                  if (v) {
                    picked.add(entry.key);
                  } else {
                    picked.remove(entry.key);
                  }
                  changed();
                },
              ),
          ],
        ),
      ],
    );
  }

  Widget bound(
    BuildContext context,
    String label,
    String value,
    ValueChanged<String> set,
  ) => Expanded(
    child: TextFormField(
      initialValue: value,
      decoration: labelled(context, label),
      keyboardType: const TextInputType.numberWithOptions(decimal: true),
      onChanged: (v) {
        set(v);
        changed();
      },
    ),
  );
  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      options(
        context.words.libraryShelfRuleState,
        'states',
        shelfChoices(context.words, 'states'),
      ),
      options(
        context.words.libraryShelfRuleRating,
        'ratings',
        shelfChoices(context.words, 'ratings'),
      ),
      options(
        context.words.libraryShelfRuleFormat,
        'formats',
        shelfChoices(context.words, 'formats'),
      ),
      if (libraries.isNotEmpty)
        options(context.words.libraryLibrary, 'libraries', libraries),
      gap(20),
      Text(context.words.clientAddedToTheLibrary),
      gap(6),
      Wrap(
        spacing: 8,
        runSpacing: 6,
        children: [
          for (final e in shelfAges(context.words).entries)
            ChoiceChip(
              label: FitLine(Text(e.value)),
              selected: (draft.days ?? 0) == e.key,
              onSelected: (_) {
                draft.days = e.key == 0 ? null : e.key;
                changed();
              },
            ),
        ],
      ),
      gap(20),
      Text(context.words.libraryRuleLengthAt(wpm)),
      gap(8),
      Row(
        children: [
          bound(
            context,
            context.words.libraryRuleShortest,
            draft.min,
            (v) => draft.min = v,
          ),
          gap(10),
          bound(
            context,
            context.words.libraryRuleLongest,
            draft.max,
            (v) => draft.max = v,
          ),
        ],
      ),
      for (final field in ['genres', 'authors', 'series'])
        Padding(
          padding: const EdgeInsets.only(top: 16),
          child: _RulePicker(
            field,
            draft.selected[field]!,
            browse,
            changed,
            key: ValueKey(field),
          ),
        ),
    ],
  );
}

class _RulePicker extends StatefulWidget {
  const _RulePicker(
    this.field,
    this.selected,
    this.browse,
    this.changed, {
    super.key,
  });
  final String field;
  final Set<String> selected;
  final Browse browse;
  final VoidCallback changed;
  @override
  State<_RulePicker> createState() => _RulePickerState();
}

class _RulePickerState extends State<_RulePicker> {
  final input = TextEditingController();
  Map<String, String> names = {};
  bool get free => widget.field == 'genres';
  @override
  void initState() {
    super.initState();
    if (!free) unawaited(load());
  }

  Future<void> load() async {
    try {
      final result = await widget.browse.index(
        widget.field == 'authors' ? GroupType.author : GroupType.series,
      );
      if (mounted) {
        setState(() => names = {for (final row in result) row.id: row.name});
      }
    } on Object catch (_) {}
  }

  void choose(String value) {
    final id = free
        ? value.trim().replaceFirst(RegExp('^#+'), '').trim()
        : value;
    if (id.isEmpty || id.length > 200) return;
    if (!free ||
        !widget.selected.any((e) => e.toLowerCase() == id.toLowerCase())) {
      widget.selected.add(id);
    }
    input.clear();
    widget.changed();
  }

  @override
  void dispose() {
    input.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final q = input.text.trim().toLowerCase();
    final matches = names.entries
        .where(
          (e) =>
              !widget.selected.contains(e.key) &&
              e.value.toLowerCase().contains(q),
        )
        .take(8);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        TextField(
          controller: input,
          onChanged: (_) => setState(() {}),
          onSubmitted: free ? choose : null,
          decoration: labelled(
            context,
            free
                ? context.words.clientAddAGenre
                : widget.field == 'authors'
                ? context.words.libraryShelfFindAuthor
                : context.words.libraryShelfFindSeries,
            end: free
                ? IconButton(
                    tooltip: context.words.clientAddGenre,
                    icon: const WpGlyph(Icons.add),
                    onPressed: q.isEmpty ? null : () => choose(input.text),
                  )
                : null,
          ),
        ),
        Wrap(
          spacing: 8,
          children: [
            for (final id in widget.selected)
              InputChip(
                label: FitLine(
                  Text(
                    free ? id : names[id] ?? context.words.libraryShelfUnknown,
                  ),
                ),
                onDeleted: () {
                  widget.selected.remove(id);
                  widget.changed();
                },
              ),
            if (q.isNotEmpty)
              for (final e in matches)
                ActionChip(
                  label: FitLine(Text(e.value)),
                  onPressed: () => choose(e.key),
                ),
          ],
        ),
      ],
    );
  }
}
