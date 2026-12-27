import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/book_privacy.dart';
import '../../data/reading_models.dart';
import '../../data/study.dart';
import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/menu_look.dart';
import '../../ui/phone_composer.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../intelligence/book_privacy.dart';
import '../intelligence/model_controls.dart';
import '../intelligence/model_words.dart';
import 'layout.dart';

class StudyModels extends StatefulWidget {
  const StudyModels(
    this.study,
    this.task,
    this.choice,
    this.change, {
    required this.needsAccount,
    super.key,
    this.original,
    this.compare,
    this.highlight = false,
    this.inComposer = false,
  });
  final Study study;
  final String task;
  final String? choice;
  final ValueChanged<String> change;
  final ValueChanged<bool> needsAccount;
  final StudyPlan? original;
  final ValueChanged<ReadingModel>? compare;
  final bool highlight, inComposer;
  @override
  State<StudyModels> createState() => _StudyModelsState();
}

class _StudyModelsState extends State<StudyModels> {
  Study get study => widget.study;
  ReadingModels get store => ReadingModels(study.api, study.reader);
  late Future<Json> future = load();
  Future<Json> load() async {
    final data = await study.api.get(
      Operation.readerIntelligence,
      reader: study.reader,
      query: {if (widget.highlight) 'book': study.book},
    );
    if (mounted) widget.needsAccount(_needsAccount(data));
    return data;
  }

  bool _needsAccount(Json data) =>
      data['bookPrivate'] != true &&
      widget.original?.answeredBy == null &&
      !ModelSettings(data).connected;
  Future<void> settings() async {
    final privacy = GlobalKey();
    await showPage<void>(
      context,
      Subpage.flowing(
        context.words.settingsIntelligenceSummary,
        (context) => ListView(
          padding: flowInsets(context, const EdgeInsets.all(20)),
          children: [
            if (widget.highlight && !study.api.isDisplay)
              BookPrivacySwitch(
                BookPrivacy(study.api, study.reader, study.book),
                grouped: true,
                key: privacy,
              ),
            ModelControls(store),
          ],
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
      if (_needsAccount(data)) {
        return const SizedBox.shrink();
      }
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
                  : available.where(
                      (m) => !all || state.choices(null).contains(m.id),
                    );
              return Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  text(
                    compare
                        ? context.words.clientCompareWith
                        : context.words.settingsChooseModel,
                    tv ? 30 : 19,
                    bold: true,
                    phone: PhoneText.body,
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
                        'once': context.words.optionsScopeOnce,
                        'feature': context.words.optionsScopeTask(
                          taskName(context.words, task),
                        ),
                        'default': context.words.optionsScopeDefault,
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
                      phone: PhoneText.second,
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
                    if (!all || !state.connected)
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
        if (!mounted) return;
        if (private) setState(() => future = load());
        if (id == null) return;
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
          } on Object catch (e) {
            if (context.mounted) toast(context, humanError(e));
            return;
          } finally {
            if (mounted) setState(() => future = load());
          }
          if (scope == 'default' && state.tasks.containsKey(task)) return;
        }
        if (id != resolved) widget.change(id);
      }

      final compact = displayOf(c).mobile && !displayOf(c).short;
      final shortcut =
          configure &&
          resolved == 'source' &&
          available.isEmpty &&
          !state.tasks.containsKey(task);
      if (displayOf(c).readerChrome &&
          !private &&
          available.isEmpty &&
          resolved == 'source' &&
          !state.tasks.containsKey(task)) {
        final w = c.words;
        return Builder(
          builder: (anchor) {
            Future<void> explain() async {
              final configure = await showGlassPopover<bool>(
                anchor,
                dismiss: w.commonClose,
                origin: widget.inComposer
                    ? AlignmentDirectional.bottomStart
                    : AlignmentDirectional.topEnd,
                width: MenuLook.widthOf(anchor),
                builder: (panel) => Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Padding(
                      padding: const EdgeInsets.symmetric(
                        horizontal: 12,
                        vertical: 10,
                      ),
                      child: text(
                        w.settingsSourcesOnlyNote,
                        16,
                        height: 1.32,
                        phone: PhoneText.body,
                      ),
                    ),
                    if (!display)
                      GlassMenuChoices<bool>([
                        null,
                        GlassMenuItem(
                          true,
                          w.settingsIntelligenceSummary,
                          Icons.settings_outlined,
                        ),
                      ]),
                  ],
                ),
              );
              if (configure == true && mounted) await settings();
            }

            return widget.inComposer
                ? ComposerChoice(w.settingsSourcesOnly, explain)
                : action(
                    w.settingsSourcesOnly,
                    null,
                    explain,
                    flat: true,
                    arrow: true,
                    menu: true,
                  );
          },
        );
      }
      if (widget.inComposer) {
        return ComposerChoice(
          widget.original?.answerLabel ??
              modelName(context.words, state, resolved),
          shortcut ? settings : () => choose(false),
        );
      }
      return Wrap(
        spacing: 12,
        runSpacing: 6,
        children: [
          action(
            widget.original?.answerLabel ??
                modelName(context.words, state, resolved),
            shortcut
                ? Icons.settings_outlined
                : compact
                ? null
                : Icons.auto_awesome_outlined,
            shortcut ? settings : () => choose(false),
            arrow: compact && !shortcut,
            tv: tv,
            flat: true,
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
