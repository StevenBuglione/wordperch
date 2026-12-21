import 'package:material_ui/material_ui.dart';

import '../../domain/model_review.dart';
import '../../domain/reading_models.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';

Future<String?> chooseModel(
  BuildContext context,
  ModelSettings state,
  String? task,
) {
  final selected = task == null
      ? state.defaultModel
      : state.tasks[task] ?? 'inherit';
  final advice = task == 'explain' ? suggestions(state) : <Priority, Advice>{};
  return showPanel<String>(
    context,
    Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          header: true,
          child: Text(
            readingTasks[task] ?? 'Default model',
            style: Theme.of(context).textTheme.titleLarge,
          ),
        ),
        if (advice.isNotEmpty) _Guide(advice),
        for (final id in state.choices(task))
          Builder(
            builder: (c) => ListTile(
              title: Text(state.label(id)),
              selected: selected == id,
              trailing: id == selected ? const WpGlyph(Icons.check) : null,
              onTap: () => Navigator.pop(c, id),
            ),
          ),
      ],
    ),
  );
}

class _Guide extends StatefulWidget {
  const _Guide(this.choices);
  final Map<Priority, Advice> choices;
  @override
  State<_Guide> createState() => _GuideState();
}

class _GuideState extends State<_Guide> {
  late Priority selected = widget.choices.keys.first;
  @override
  Widget build(BuildContext context) {
    final value = widget.choices[selected]!;
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(context.words.clientTestedForExplain),
            Wrap(
              spacing: 8,
              children: [
                for (final p in widget.choices.keys)
                  ChoiceChip(
                    label: Text(p.title),
                    selected: p == selected,
                    onSelected: (_) => setState(() => selected = p),
                  ),
              ],
            ),
            Semantics(
              liveRegion: true,
              child: Text(
                '${value.model.label}\n${value.useful} of 17 useful answers · 7 abstentions\nWarm ${value.warm} ms · Cold ${value.cold} ms',
              ),
            ),
            TextButton(
              onPressed: () => Navigator.pop(context, value.model.id),
              child: Text('Use ${value.model.label}'),
            ),
          ],
        ),
      ),
    );
  }
}
