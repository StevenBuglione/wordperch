import 'package:material_ui/material_ui.dart';

import '../../data/browse.dart';
import '../../domain/shelf_draft.dart';
import '../../kit.dart';
import '../i18n/language.dart';
import '../settings/form_sheet.dart';
import '../settings/heading.dart';
import '../settings/phone_choice.dart';
import '../settings/phone_rows.dart';
import 'rule_pages.dart';
import 'shelf_words.dart';

class SmartRules extends StatelessWidget {
  const SmartRules(
    this.draft,
    this.changed,
    this.browse,
    this.libraries,
    this.count, {
    super.key,
  });
  final ShelfDraft draft;
  final VoidCallback changed;
  final Browse browse;
  final Map<String, String> libraries;
  final int? count;

  Widget _rule(BuildContext context, String title, String field, Widget page) {
    final value = shelfRule(context.words, draft, field, libraries);
    return PhoneRow(
      title,
      value: value.isEmpty ? context.words.libraryFilterAll : value,
      onTap: () => openPreference<void>(context, page),
    );
  }

  Widget _choices(
    BuildContext context,
    String title,
    String field, [
    Map<String, String>? choices,
  ]) => _rule(
    context,
    title,
    field,
    RuleChoices(
      title,
      choices ?? shelfChoices(context.words, field),
      draft.selected[field]!,
      changed,
    ),
  );

  Widget _names(
    BuildContext context,
    String title,
    String find,
    String field,
    GroupType group,
  ) => _rule(
    context,
    title,
    field,
    RuleNames(
      title,
      find,
      () async => {for (final e in await browse.index(group)) e.id: e.name},
      draft.selected[field]!,
      changed,
    ),
  );

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final days = draft.days;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        PhoneGroup([
          _choices(context, w.libraryShelfRuleState, 'states'),
          _choices(context, w.libraryShelfRuleRating, 'ratings'),
          _choices(context, w.libraryShelfRuleFormat, 'formats'),
          if (libraries.isNotEmpty)
            _choices(context, w.libraryLibrary, 'libraries', libraries),
          _rule(
            context,
            w.libraryBookFactGenres,
            'genres',
            RuleGenres(draft.selected['genres']!, changed),
          ),
          _names(
            context,
            w.libraryAuthors,
            w.libraryShelfFindAuthor,
            'authors',
            GroupType.author,
          ),
          _names(
            context,
            w.librarySeries,
            w.libraryShelfFindSeries,
            'series',
            GroupType.series,
          ),
          PhoneChoice<int>(w.clientAddedToTheLibrary, shelfAges(w), days ?? 0, (
            chosen,
          ) {
            draft.days = chosen == 0 ? null : chosen;
            changed();
          }, fallback: w.libraryShelfRuleAddedDays(days ?? 0, days)),
        ]),
        PhoneGroup(
          [
            _Hours(w.libraryRuleShortest, draft.min, (v) {
              draft.min = v;
              changed();
            }),
            _Hours(w.libraryRuleLongest, draft.max, (v) {
              draft.max = v;
              changed();
            }),
          ],
          title: w.libraryRuleLength,
          footer: w.libraryRuleLengthNote,
          after: 0,
        ),
        _Found(draft.ruleError, count),
      ],
    );
  }
}

class _Hours extends StatelessWidget {
  const _Hours(this.label, this.value, this.set);
  final String label, value;
  final ValueChanged<String> set;

  @override
  Widget build(BuildContext context) {
    final large = MediaQuery.textScalerOf(context).scale(20) > 25;
    final tone = Tones.of(context);
    final title = ExcludeSemantics(
      child: text(label, PhoneType.row, tracking: -.12),
    );
    final field = Semantics(
      label: label,
      child: TextFormField(
        initialValue: value,
        keyboardType: const TextInputType.numberWithOptions(decimal: true),
        textAlign: large ? TextAlign.start : TextAlign.end,
        style: type(17, color: tone.accent, tracking: -.25),
        decoration: preferenceInput(context, context.words.adminNoLimit),
        onChanged: set,
      ),
    );
    return Padding(
      padding: EdgeInsets.symmetric(horizontal: 20, vertical: large ? 12 : 3),
      child: large
          ? Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [title, field],
            )
          : Row(
              spacing: 10,
              children: [
                Expanded(child: title),
                Expanded(child: field),
              ],
            ),
    );
  }
}

class _Found extends StatelessWidget {
  const _Found(this.problem, this.count);
  final ShelfProblem? problem;
  final int? count;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsetsDirectional.fromSTEB(20, 9, 18, 30),
    child: Semantics(
      liveRegion: true,
      child: text(
        switch ((problem, count)) {
          (final problem?, _) => shelfProblem(context.words, problem),
          (_, final count?) => context.words.settingsBooks(count, count),
          _ => '',
        },
        PhoneType.note,
        tracking: -.1,
        color: problem == null ? muted : Tones.of(context).danger,
      ),
    ),
  );
}
