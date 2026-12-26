import 'package:material_ui/material_ui.dart';

import '../../domain/reading_models.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';

Future<String?> chooseModel(
  BuildContext context,
  ModelSettings state,
  String? task,
) {
  final selected = task == null
      ? state.defaultModel
      : state.tasks[task] ?? 'inherit';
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
