import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/ai_accounts.dart';
import '../../data/api.dart';
import '../../data/model_usage.dart';
import '../../data/reading_models.dart';
import '../../data/spending.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/item.dart';
import '../settings/pane.dart';
import 'consent.dart';
import 'free_options.dart';
import 'model_guide.dart';
import 'model_overview.dart';
import 'model_words.dart';
import 'usage_section.dart';

class ModelControls extends StatefulWidget {
  const ModelControls(
    this.store, {
    this.account,
    this.byFeature = false,
    this.overview = true,
    super.key,
  });
  final ReadingModels store;
  final AiAccount? account;
  final bool byFeature, overview;
  @override
  State<ModelControls> createState() => _ModelControlsState();
}

class _ModelControlsState extends State<ModelControls> {
  ModelSettings? current;
  bool saving = false, loading = true;
  Retold? noticeSaid;
  String? get notice => noticeSaid?.call(shownWords);
  @override
  void initState() {
    super.initState();
    unawaited(reload());
  }

  Future<void> reload() async {
    if (!mounted) return;
    loading = true;
    try {
      final value = await widget.store.read();
      if (mounted) {
        setState(() {
          current = value;
          loading = false;
        });
      }
    } on Object catch (e) {
      if (mounted) {
        setState(() {
          noticeSaid = (_) => humanError(e);
          loading = false;
          current = null;
        });
      }
    }
  }

  Future<bool> save(Json changes, {bool reset = false}) async {
    if (!mounted ||
        saving ||
        loading ||
        current == null ||
        widget.store.api.isDisplay ||
        displayOf(context).couch) {
      return false;
    }
    setState(() {
      saving = true;
      noticeSaid = null;
    });
    try {
      final next = await widget.store.save(current!, changes, reset: reset);
      if (!mounted) return false;
      setState(() => current = next);
      return true;
    } on Object catch (e) {
      if (mounted) {
        noticeSaid = (_) => humanError(e);
        await reload();
      }
      return false;
    } finally {
      if (mounted) setState(() => saving = false);
    }
  }

  Future<void> pick(String? task) async {
    final state = current!;
    final id = await chooseModel(context, state, task);
    if (!mounted ||
        id == null ||
        id ==
            (task == null
                ? state.defaultModel
                : state.tasks[task] ?? 'inherit')) {
      return;
    }
    await save(state.choose(task, id));
  }

  Future<void> features() async {
    await openPreference<void>(
      context,
      Subpage.flowing(
        (w) => w.settingsByFeature,
        (context) => Align(
          alignment: Alignment.topCenter,
          child: ConstrainedBox(
            constraints: BoxConstraints(maxWidth: settingsColumn(context, 720)),
            child: ListView(
              padding: flowInsets(context, const EdgeInsets.all(16)),
              children: [ModelControls(widget.store, byFeature: true)],
            ),
          ),
        ),
      ),
    );
    if (mounted) await reload();
  }

  @override
  Widget build(BuildContext context) {
    final state = current;
    final shared = widget.store.api.isDisplay || displayOf(context).couch;
    if (shared && (widget.account != null || widget.byFeature)) {
      return const SizedBox.shrink();
    }
    if (state == null) {
      return loading
          ? const LinearProgressIndicator()
          : SettingsList([
              SettingsItem(
                notice ?? context.words.settingsModelsUnavailable,
                value: context.words.commonTryAgain,
                onTap: reload,
              ),
            ]);
    }
    return Semantics(
      container: true,
      explicitChildNodes: true,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (saving) const LinearProgressIndicator(),
          if (notice != null) Semantics(liveRegion: true, child: Text(notice!)),
          IgnorePointer(
            ignoring: saving || loading,
            child: ExcludeFocus(
              excluding: saving || loading,
              child: widget.byFeature
                  ? SettingsList(
                      [
                        for (final task in readingTasks)
                          SettingsItem(
                            taskName(context.words, task),
                            value: runningName(context.words, state, task),
                            detail: runningReason(context.words, state, task),
                            onTap: () => pick(task),
                          ),
                        if (state.tasks.isNotEmpty)
                          SettingsItem(
                            context.words.settingsReset,
                            action: SettingAction.destructive,
                            onTap: () =>
                                save({'tasks': const <String, String>{}}),
                          ),
                      ],
                      title: context.words.settingsModelOverrides,
                      note: context.words.aiChoiceNote,
                    )
                  : widget.account == null && !widget.overview
                  ? const SizedBox.shrink()
                  : widget.account == null
                  ? ModelOverview(
                      state,
                      shared: shared,
                      choose: () => pick(null),
                      features: features,
                      save: save,
                    )
                  : _account(widget.account!, state),
            ),
          ),
          if (!shared && widget.account == null && !widget.byFeature)
            UsageSection(
              ModelUsage(widget.store.api, widget.store.reader),
              state.usage == null ? null : UsageSummary(state.usage!),
              state.recent.map(ModelReceipt.new).toList(),
              reload: reload,
            ),
        ],
      ),
    );
  }

  Widget _account(AiAccount account, ModelSettings state) {
    final store = widget.store;
    final option = state.find('account:${account.id}');
    final tasks = readingTasks.where(
      (key) => option?.tasks.contains(key) == true,
    );
    final connected = account.state != 'signed_out';
    return Column(
      children: [
        if (account.id == 'openrouter')
          FreeOptions(
            store,
            state,
            connected: connected,
            save: save,
            reload: reload,
          ),
        if (account.id == 'openai' && connected)
          SettingsList([
            ConsentRow(Spending(store.api, store.reader), account.id),
          ]),
        if (option != null && tasks.isNotEmpty) ...[
          if (!displayOf(context).mobile) ...[
            SettingsList(
              [
                for (final key in tasks)
                  SettingsItem(
                    taskName(context.words, key),
                    value: state.tasks.containsKey(key)
                        ? modelName(context.words, state, state.tasks[key]!)
                        : context.words.optionsScopeDefault,
                  ),
              ],
              title: context.words.settingsFeatures,
              note: option.ready
                  ? state.effective?.id == option.id
                        ? context.words.aiModelEverywhere(account.label)
                        : context.words.aiModelByDefault
                  : context.words.settingsFeaturesNoteAdd,
            ),
            SettingsList([
              if (tasks.any(
                (key) => option.supports(key) && state.tasks[key] != option.id,
              ))
                SettingsItem(
                  context.words.settingsUseForEveryFeature(account.label),
                  action: SettingAction.perform,
                  onTap: () => save(state.useAll(option.id)),
                ),
              SettingsItem(
                context.words.settingsByFeature,
                detail: context.words.settingsChooseModelEach,
                disclose: true,
                onTap: features,
              ),
            ]),
          ],
        ],
      ],
    );
  }
}
