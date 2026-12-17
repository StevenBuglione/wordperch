import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../../data/computer_links.dart';
import 'personal_sample.dart';
import 'package:flutter/material.dart';
import '../../data/ai_accounts.dart';
import '../../data/api.dart';
import '../../data/reading_models.dart';
import '../../data/spending.dart';
import '../components.dart';
import '../panel_row.dart';
import 'consent.dart';
import 'free_options.dart';
import 'model_guide.dart';
import '../../data/model_usage.dart';
import 'usage_section.dart';
import 'model_overview.dart';
import 'companion_panel.dart';
import 'computers.dart';

class ModelControls extends StatefulWidget {
  const ModelControls(
    this.store, {
    this.account,
    this.byFeature = false,
    super.key,
  });
  final ReadingModels store;
  final AiAccount? account;
  final bool byFeature;
  @override
  State<ModelControls> createState() => _ModelControlsState();
}

class _ModelControlsState extends State<ModelControls> {
  ModelSettings? current;
  bool saving = false, loading = true;
  String? notice;
  @override
  void initState() {
    super.initState();
    reload();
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
    } catch (e) {
      if (mounted) {
        setState(() {
          notice = humanError(e);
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
      notice = null;
    });
    try {
      final next = await widget.store.save(current!, changes, reset: reset);
      if (!mounted) return false;
      setState(() => current = next);
      return true;
    } catch (e) {
      if (mounted) {
        notice = humanError(e);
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
    await showPage<void>(
      context,
      Subpage(
        context.words.settingsByFeature,
        Align(
          alignment: Alignment.topCenter,
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 720),
            child: ListView(
              padding: const EdgeInsets.all(16),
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
          : ListTile(
              title: Text(notice ?? 'Models unavailable'),
              trailing: const WpGlyph(Icons.refresh),
              onTap: reload,
            );
    }
    final personal = widget.store.api.personal;
    if (!shared &&
        widget.account == null &&
        !widget.byFeature &&
        state.pairing &&
        personal != null &&
        personal.sampleOnly) {
      return PersonalSample(
        personal,
        ComputerLinks(widget.store.api, widget.store.reader),
        key: ValueKey((personal, widget.store.reader)),
      );
    }
    return Semantics(
      container: true,
      explicitChildNodes: true,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (state.companionPractice &&
              widget.account == null &&
              !widget.byFeature)
            CompanionPanel(widget.store),
          if (saving) const LinearProgressIndicator(),
          if (notice != null) Semantics(liveRegion: true, child: Text(notice!)),
          IgnorePointer(
            ignoring: saving || loading,
            child: ExcludeFocus(
              excluding: saving || loading,
              child: widget.byFeature
                  ? Column(
                      children: [
                        ListTile(
                          title: Text(context.words.settingsModelOverrides),
                          subtitle: Text(
                            context.words.settingsModelOverridesNote,
                          ),
                        ),
                        for (final task in readingTasks.keys)
                          ListTile(
                            title: Text(readingTasks[task]!),
                            subtitle: Text(
                              state.tasks.containsKey(task)
                                  ? state.label(state.tasks[task]!)
                                  : context.words.optionsScopeDefault,
                            ),
                            trailing: const WpGlyph(Icons.chevron_right),
                            onTap: () => pick(task),
                          ),
                      ],
                    )
                  : widget.account == null
                  ? ModelOverview(
                      state,
                      shared: shared,
                      choose: () => pick(null),
                      features: features,
                      save: save,
                      reload: reload,
                    )
                  : _account(widget.account!, state),
            ),
          ),
          if (!shared &&
              widget.account == null &&
              !widget.byFeature &&
              state.pairing)
            ComputerRow(widget.store, state.trials),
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
    final tasks = readingTasks.keys.where(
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
          ConsentRow(Spending(store.api, store.reader), account.id),
        if (option != null && tasks.isNotEmpty) ...[
          ListTile(
            title: Text(context.words.settingsFeatures),
            subtitle: Text(
              option.ready
                  ? 'Each feature uses ${account.label} only when you choose it here or under By feature.'
                  : context.words.settingsFeaturesNoteAdd,
            ),
          ),
          for (final key in tasks)
            PanelRow(
              ListTile(
                title: Text(readingTasks[key]!),
                subtitle: Text(
                  state.tasks.containsKey(key)
                      ? state.label(state.tasks[key]!)
                      : context.words.settingsNotSet,
                ),
              ),
            ),
          if (tasks.any(
            (key) => option.supports(key) && state.tasks[key] != option.id,
          ))
            ListTile(
              title: Text('Use ${account.label} for every feature'),
              subtitle: Text(
                tasks
                    .where(option.supports)
                    .map((k) => readingTasks[k]!)
                    .join(', '),
              ),
              onTap: () => save(state.useAll(option.id)),
            ),
          ListTile(
            title: Text(context.words.settingsByFeature),
            subtitle: Text(context.words.settingsChooseModelEach),
            trailing: const WpGlyph(Icons.chevron_right),
            onTap: features,
          ),
        ] else if (account.harness == 'OpenCode')
          ListTile(
            title: Text(context.words.settingsNotYet),
            subtitle: Text(context.words.clientYourServerCanTAnswerWithThis),
          ),
      ],
    );
  }
}
