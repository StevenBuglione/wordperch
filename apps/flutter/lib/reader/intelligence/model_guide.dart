import 'package:material_ui/material_ui.dart';

import '../../domain/reading_models.dart';
import '../../ui/unbroken.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import 'model_words.dart';

String runningName(ReaderStrings w, ModelSettings state, String task) {
  final running = state.running(task);
  return switch (running.reason) {
    ModelReason.sourcesOnly => w.optionsSourcesOnly,
    ModelReason.nothingConnected => w.aiChoiceNone,
    ModelReason.choiceUnavailable =>
      state.find(running.wanted)?.service ?? w.optionsUnavailable,
    _ => switch (running.model) {
      final model? when model.service == model.label => model.label,
      final model? => '${model.service} · ${modelTitle(w, model.label)}',
      null => w.optionsUnavailable,
    },
  };
}

String? runningReason(ReaderStrings w, ModelSettings state, String task) =>
    switch (state.running(task).reason) {
      ModelReason.choiceUnavailable => w.aiChoiceMissing,
      ModelReason.chosenForTask => w.aiChoiceForThis,
      ModelReason.sourcesOnly when state.tasks.containsKey(task) =>
        w.aiChoiceForThis,
      ModelReason.chosenAsDefault ||
      ModelReason.sourcesOnly => w.aiChoiceDefault,
      ModelReason.automatic => w.phoneModelAuto,
      ModelReason.bookKeptPrivate || ModelReason.nothingConnected => null,
    };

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
    Builder(
      builder: (context) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Semantics(
            header: true,
            child: Unbroken.of(
              context,
              Text(
                task == null
                    ? context.words.optionsDefaultModel
                    : taskName(context.words, task),
                style: Theme.of(context).textTheme.titleLarge,
              ),
            ),
          ),
          for (final id in state.choices(task))
            Builder(
              builder: (c) => ListTile(
                title: Text(modelName(context.words, state, id)),
                selected: selected == id,
                trailing: id == selected ? const WpGlyph(Icons.check) : null,
                onTap: () => Navigator.pop(c, id),
              ),
            ),
        ],
      ),
    ),
  );
}
