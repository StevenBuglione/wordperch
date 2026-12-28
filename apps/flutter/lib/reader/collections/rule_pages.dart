import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../account_controls.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../settings/form_sheet.dart';
import '../settings/heading.dart';
import '../settings/phone_rows.dart';

class RuleField extends StatelessWidget {
  const RuleField(
    this.label, {
    this.input,
    this.initial,
    this.hint,
    this.changed,
    this.done,
    this.lines = 1,
    this.end,
    super.key,
  });
  final String label;
  final String? initial, hint;
  final TextEditingController? input;
  final ValueChanged<String>? changed, done;
  final int lines;
  final Widget? end;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 3),
    child: Semantics(
      label: label,
      child: TextFormField(
        controller: input,
        initialValue: initial,
        onChanged: changed,
        onFieldSubmitted: done,
        minLines: 1,
        maxLines: lines,
        textCapitalization: TextCapitalization.sentences,
        style: type(17, color: Tones.of(context).ink, tracking: -.12),
        decoration: preferenceInput(
          context,
          hint ?? label,
        ).copyWith(suffixIcon: end),
      ),
    ),
  );
}

class _RulePage extends StatelessWidget {
  const _RulePage(this.title, this.groups);
  final String title;
  final List<Widget> groups;

  @override
  Widget build(BuildContext context) => PreferencePage.flowing(
    title,
    (context) => ListView(
      keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
      padding: formInsets(context),
      children: groups,
    ),
  );
}

class RuleChoices extends StatefulWidget {
  const RuleChoices(
    this.title,
    this.choices,
    this.picked,
    this.changed, {
    super.key,
  });
  final String title;
  final Map<String, String> choices;
  final Set<String> picked;
  final VoidCallback changed;

  @override
  State<RuleChoices> createState() => _RuleChoicesState();
}

class _RuleChoicesState extends State<RuleChoices> {
  @override
  Widget build(BuildContext context) => _RulePage(widget.title, [
    PhoneGroup([
      for (final MapEntry(:key, :value) in widget.choices.entries)
        _Pick(value, widget.picked, key, () => setState(widget.changed)),
    ]),
  ]);
}

class _Pick extends StatelessWidget {
  const _Pick(this.name, this.picked, this.id, this.changed);
  final String name, id;
  final Set<String> picked;
  final VoidCallback changed;

  @override
  Widget build(BuildContext context) {
    final active = picked.contains(id);
    return PhoneRow(
      name,
      disclosure: false,
      selected: active,
      trailing: PhoneCheck(active),
      onTap: () {
        if (!picked.remove(id)) picked.add(id);
        changed();
      },
    );
  }
}

class RuleNames extends StatefulWidget {
  const RuleNames(
    this.title,
    this.find,
    this.load,
    this.picked,
    this.changed, {
    super.key,
  });
  final String title, find;
  final Future<Map<String, String>> Function() load;
  final Set<String> picked;
  final VoidCallback changed;

  @override
  State<RuleNames> createState() => _RuleNamesState();
}

class _RuleNamesState extends State<RuleNames> {
  static const _step = 40, _searchable = 8;
  late Future<Map<String, String>> names = widget.load();
  late final first = widget.picked.toSet();
  String query = '';
  int shown = _step;

  @override
  Widget build(BuildContext context) => _RulePage(widget.title, [
    Pending(names, _list, retry: () => setState(() => names = widget.load())),
  ]);

  Widget _list(Map<String, String> names) {
    final w = context.words;
    final wanted = query.trim().toLowerCase();
    final all = {
      for (final id in first) id: names[id] ?? w.libraryShelfUnknown,
      ...names,
    };
    final found = [
      for (final entry in all.entries)
        if (entry.value.toLowerCase().contains(wanted)) entry,
    ];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (all.length > _searchable)
          PhoneGroup([
            RuleField(
              widget.find,
              changed: (typed) => setState(() {
                query = typed;
                shown = _step;
              }),
            ),
          ], after: 18),
        PhoneGroup([
          if (found.isEmpty) PhoneRow(w.ownerLibraryNoMatch),
          for (final MapEntry(:key, :value) in found.take(shown))
            _Pick(value, widget.picked, key, () => setState(widget.changed)),
          if (found.length > shown)
            PhoneRow(
              w.ownerLibraryMore,
              disclosure: false,
              tint: Tones.of(context).accent,
              onTap: () => setState(() => shown += _step),
            ),
        ]),
      ],
    );
  }
}

class RuleGenres extends StatefulWidget {
  const RuleGenres(this.picked, this.changed, {super.key});
  final Set<String> picked;
  final VoidCallback changed;

  @override
  State<RuleGenres> createState() => _RuleGenresState();
}

class _RuleGenresState extends State<RuleGenres> {
  static const _longest = 200;
  final input = TextEditingController();

  @override
  void dispose() {
    input.dispose();
    super.dispose();
  }

  void _add() {
    final genre = input.text.trim().replaceFirst(RegExp('^#+'), '').trim();
    if (genre.isEmpty || genre.length > _longest) return;
    final known = widget.picked.map((g) => g.toLowerCase());
    input.clear();
    if (!known.contains(genre.toLowerCase())) widget.picked.add(genre);
    setState(widget.changed);
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return PopScope<void>(
      onPopInvokedWithResult: (left, _) {
        if (left) _add();
      },
      child: _RulePage(w.libraryBookFactGenres, [
        PhoneGroup([
          RuleField(
            w.clientAddAGenre,
            input: input,
            changed: (_) => setState(() {}),
            done: (_) => _add(),
            end: input.text.trim().isEmpty
                ? null
                : IconButton(
                    tooltip: w.clientAddGenre,
                    icon: const WpGlyph(Icons.add),
                    onPressed: _add,
                  ),
          ),
          for (final genre in widget.picked)
            PhoneRow(
              genre,
              trailing: IconButton(
                tooltip: w.composerRemove(genre),
                icon: const WpGlyph(Icons.close, size: 20),
                onPressed: () {
                  widget.picked.remove(genre);
                  setState(widget.changed);
                },
              ),
            ),
        ]),
      ]),
    );
  }
}
