import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../../data/highlight_routes.dart';
import '../../data/computer_links.dart';
import 'highlight_actions.dart';
import 'package:flutter/material.dart';
import '../../data/api.dart';
import '../../data/book_privacy.dart';
import '../../data/reading_models.dart';
import '../../data/study.dart';
import '../../kit.dart';
import '../components.dart';
import '../intelligence/book_privacy.dart';
import '../intelligence/model_controls.dart';
import 'layout.dart';

class StudyModels extends StatefulWidget {
  const StudyModels(
    this.study,
    this.task,
    this.choice,
    this.change, {
    super.key,
    this.original,
    this.compare,
    this.highlight = false,
    this.quote,
    this.onHighlight,
    this.onPersonal,
    this.setup,
  });
  final Study study;
  final String task;
  final String? choice;
  final ValueChanged<String> change;
  final StudyPlan? original;
  final ValueChanged<ReadingModel>? compare;
  final bool highlight;
  final String? quote;
  final ValueChanged<List<Choice>>? onHighlight;
  final ValueChanged<PersonalModel>? onPersonal;
  final VoidCallback? setup;
  @override
  State<StudyModels> createState() => _StudyModelsState();
}

class _StudyModelsState extends State<StudyModels> {
  Study get study => widget.study;
  ReadingModels get store => ReadingModels(study.api, study.reader);
  late Future<Json> future = load();
  Future<Json> load() => study.api.get(
    Operation.readerIntelligence,
    reader: study.reader,
    query: {if (widget.highlight) 'book': study.book},
  );
  Future<void> settings() async {
    await showPage<void>(
      context,
      Subpage(
        context.words.settingsIntelligenceSummary,
        ListView(
          padding: const EdgeInsets.all(20),
          children: [ModelControls(store)],
        ),
      ),
    );
    if (mounted) setState(() => future = load());
  }

  @override
  Widget build(BuildContext context) => FutureBuilder<Json>(
    future: future,
    builder: (c, snap) {
      if (!snap.hasData) return const SizedBox.shrink();
      final data = snap.requireData, task = widget.task;
      final private = data['bookPrivate'] == true;
      final state = ModelSettings(data);
      final tv = displayOf(c).couch;
      final display = study.api.isDisplay || tv;
      final available = state.ranked.where((m) => m.supports(task)).toList();
      final answered = widget.original?.answeredBy;
      final current =
          answered ?? widget.choice ?? state.tasks[task] ?? state.defaultModel;
      final resolved = current == 'auto' ? state.autoId ?? 'source' : current;
      final alternatives = available.where((m) => m.id != answered);
      final configure = !display && widget.highlight && !private;
      Future<void> choose(bool compare) async {
        var scope = 'once';
        final id = await showPanel<String>(
          context,
          StatefulBuilder(
            builder: (ctx, refresh) {
              final all = scope == 'default';
              final choices = compare
                  ? alternatives
                  : available.where((m) => !all || m.asDefault);
              return Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  text(
                    compare
                        ? context.words.clientCompareWith
                        : context.words.settingsChooseModel,
                    tv ? 30 : 19,
                    bold: true,
                  ),
                  gap(12),
                  if (!compare && private && !display && widget.highlight)
                    BookPrivacySwitch(
                      BookPrivacy(study.api, study.reader, study.book),
                    ),
                  if (!display &&
                      !compare &&
                      (available.isNotEmpty || state.tasks.containsKey(task)))
                    Options(
                      {
                        'once': 'Just once',
                        'feature': 'For ${readingTasks[task]}',
                        'default': 'Default',
                      },
                      scope,
                      (v) => refresh(() => scope = v),
                    ),
                  if (choices.isEmpty)
                    text(
                      tv
                          ? context.words.clientConnectAnAIAccountOnYourPhone
                          : context.words.clientNoAIAccountIsConnected,
                      tv ? 23 : 16,
                      color: muted,
                    ),
                  for (final model in choices)
                    ListTile(
                      title: Text(model.label),
                      subtitle: Text(model.service),
                      selected: model.id == resolved,
                      trailing: model.id == resolved
                          ? const WpGlyph(Icons.check)
                          : null,
                      onTap: () => Navigator.pop(ctx, model.id),
                    ),
                  if (!compare) ...[
                    ListTile(
                      title: Text(context.words.settingsSourcesOnly),
                      selected: resolved == 'source',
                      onTap: () => Navigator.pop(ctx, 'source'),
                    ),
                    if (configure)
                      ListTile(
                        title: Text(context.words.settingsIntelligenceSummary),
                        onTap: () => Navigator.pop(ctx, 'settings'),
                      ),
                  ],
                ],
              );
            },
          ),
        );
        if (!mounted || id == null) return;
        if (id == 'settings') return settings();
        if (compare) {
          widget.compare!(state.find(id)!);
          return;
        }
        if (scope != 'once' && !display) {
          try {
            await store.save(
              state,
              state.choose(scope == 'default' ? null : task, id),
            );
          } catch (e) {
            if (context.mounted) toast(context, humanError(e));
            return;
          } finally {
            if (mounted) setState(() => future = load());
          }
          if (scope == 'default' && state.tasks.containsKey(task)) return;
        }
        if (id != resolved) widget.change(id);
      }

      final shortcut =
          configure &&
          resolved == 'source' &&
          available.isEmpty &&
          !state.tasks.containsKey(task) &&
          (data['highlightChoices'] as List? ?? const []).isEmpty;
      return Wrap(
        spacing: 12,
        runSpacing: 6,
        children: [
          action(
            widget.original?.answerLabel ?? state.label(resolved),
            shortcut ? Icons.settings_outlined : Icons.auto_awesome_outlined,
            shortcut ? settings : () => choose(false),
            tv: tv,
            flat: true,
          ),
          if (configure &&
              task == 'explain' &&
              widget.quote != null &&
              widget.onHighlight != null &&
              widget.onPersonal != null)
            HighlightActions(
              study,
              data,
              widget.quote!,
              widget.onHighlight!,
              widget.onPersonal!,
              widget.setup,
              key: ValueKey((data, study.reader, study.book, widget.quote)),
            ),
          if (!private &&
              answered != null &&
              widget.original?.comparable == true &&
              widget.compare != null &&
              alternatives.isNotEmpty)
            action(
              context.words.optionsCompare,
              Icons.compare_arrows,
              () => choose(true),
              tv: tv,
            ),
        ],
      );
    },
  );
}
