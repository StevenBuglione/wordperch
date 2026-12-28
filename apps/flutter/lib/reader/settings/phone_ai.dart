import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/model_usage.dart';
import '../../data/reader_grants.dart';
import '../../data/reading_models.dart';
import '../../domain/settings_map.dart';
import '../../kit.dart';
import '../account_preferences.dart';
import '../components.dart';
import '../connections/grants.dart';
import '../i18n/language.dart';
import '../intelligence/model_guide.dart';
import '../intelligence/model_words.dart';
import '../intelligence/recent_activity.dart';
import '../library_session.dart';
import '../server/live_tile.dart';
import '../server/settings_list.dart' show SettingsGroup, SettingsLine;
import '../slots.dart';
import '../speech_prompt.dart';
import '../wide/settings_ai.dart';
import 'heading.dart';
import 'item.dart';
import 'pane.dart';
import 'phone_choice.dart';
import 'phone_rows.dart';
import 'talk.dart';

class PhoneAiPage extends StatelessWidget implements BroadSettings {
  const PhoneAiPage(this.session, {super.key});
  final LibrarySession session;

  @override
  bool get broad => true;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final asks = session.reader.canAsk && !session.offline;
    final wide = asks && SettingsPane.holds(context);
    if (wide) {
      return PhoneSettingsPage(w.phoneAiVoice, [
        PaneColumns(
          [_Models(session)],
          [
            TalkSettings(session, key: const ValueKey(PhoneSetting.voiceAgent)),
            const SpeechAvailability(key: ValueKey(PhoneSetting.speechInput)),
            SettingsGroup([
              SettingsLine(
                w.clientWhatAIHasRead,
                key: const ValueKey(PhoneSetting.aiReadingLog),
                leading: const LiveTile(ServerPlace.restore),
                open: () =>
                    openPreference<void>(context, ReadingLog(session.account)),
              ),
              SettingsLine(
                w.phoneAiApps,
                key: const ValueKey(PhoneSetting.aiApps),
                detail: w.phoneAiAppsNote,
                leading: const LiveTile(ServerPlace.plugins),
                open: () => openPreference<void>(
                  context,
                  GrantPage(session.api, ReaderGrant.agent, agents: true),
                ),
              ),
            ], footer: w.phoneSpoilersNote),
          ],
        ),
      ]);
    }
    return PhoneSettingsPage(w.phoneAiVoice, [
      if (asks) ...[
        _Models(session),
        TalkSettings(session, key: const ValueKey(PhoneSetting.voiceAgent)),
        const SpeechAvailability(key: ValueKey(PhoneSetting.speechInput)),
      ] else
        Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(20, 0, 18, 24),
          child: text(
            session.offline ? w.phoneAiOffline : w.phoneAiOff,
            PhoneType.row,
            color: muted,
          ),
        ),
      if (!asks && !session.offline)
        PhoneGroup([
          PhoneRow(
            w.phoneReadAloudSent,
            onTap: () => openPreference<void>(
              context,
              RecentActivity(ModelUsage(session.api, session.reader.id)),
            ),
          ),
        ]),
      if (asks)
        PhoneGroup([
          PhoneRow(
            w.clientWhatAIHasRead,
            key: const ValueKey(PhoneSetting.aiReadingLog),
            onTap: () =>
                openPreference<void>(context, ReadingLog(session.account)),
          ),
          PhoneRow(
            w.phoneAiApps,
            key: const ValueKey(PhoneSetting.aiApps),
            subtitle: w.phoneAiAppsNote,
            onTap: () => openPreference<void>(
              context,
              GrantPage(session.api, ReaderGrant.agent, agents: true),
            ),
          ),
        ], footer: w.phoneSpoilersNote),
    ]);
  }
}

class _Models extends StatefulWidget {
  const _Models(this.session);
  final LibrarySession session;
  @override
  State<_Models> createState() => _ModelsState();
}

class _ModelsState extends State<_Models> {
  late final store = ReadingModels(
    widget.session.api,
    widget.session.reader.id,
  );
  ModelSettings? state;
  bool busy = true, failed = false;

  @override
  void initState() {
    super.initState();
    unawaited(load());
  }

  Future<void> _use(Future<ModelSettings> Function() work) async {
    try {
      final next = await work();
      if (mounted) {
        setState(() {
          state = next;
          failed = false;
        });
      }
    } on Object catch (error) {
      if (mounted) {
        setState(() => failed = state == null);
        if (state != null) toast(context, humanError(error));
      }
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Future<void> load() => _use(store.read);

  Future<void> save(ModelSettings from, Json change) async {
    if (busy) return;
    setState(() => busy = true);
    await _use(() => store.save(from, change));
  }

  Future<void> accounts() async {
    await openPreference<void>(context, aiAccountsPage(widget.session));
    if (mounted) await load();
  }

  Future<void> choose(ModelSettings from) async {
    final id = await chooseModel(context, from, null);
    if (!mounted || id == null || id == from.defaultModel) return;
    await save(from, from.choose(null, id));
  }

  static bool _missing(ModelSettings? state) =>
      state?.running('ask').reason == ModelReason.choiceUnavailable &&
      !state!.tasks.containsKey('ask');

  Widget _resets(ReaderStrings w, ModelSettings state) => SettingsItem(
    w.settingsReset,
    action: SettingAction.perform,
    onTap: busy ? null : () => save(state, {'defaultModel': 'auto'}),
  );

  Widget _wide(BuildContext context, ModelSettings? state, bool selectable) {
    final w = context.words;
    final model = state?.effective;
    final usable = model?.asDefault == true;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        AiAccountsCard(
          widget.session,
          () => unawaited(load()),
          key: const ValueKey(PhoneSetting.aiAccounts),
        ),
        PhoneGroup(
          [
            if (failed)
              PhoneRow(
                w.settingsModel,
                value: w.commonTryAgain,
                disclosure: false,
                onTap: load,
              )
            else if (state == null || !selectable && !busy)
              PhoneRow(
                w.settingsModel,
                key: const ValueKey(PhoneSetting.model),
                value: state == null ? null : w.phoneModelNone,
              )
            else
              PhoneChoice<String>(
                w.settingsModel,
                {
                  for (final id in state.choices(null))
                    id: switch (id) {
                      'auto' when usable && state.defaultModel == 'auto' =>
                        w.wideModelPicked(model!.label),
                      'auto' => w.phoneModelAuto,
                      'source' => w.optionsSourcesOnly,
                      _ => modelName(w, state, id),
                    },
                },
                state.defaultModel,
                (id) => unawaited(save(state, state.choose(null, id))),
                key: const ValueKey(PhoneSetting.model),
                fallback: _missing(state)
                    ? w.aiChoiceMissing
                    : w.phoneModelNone,
              ),
            if (state != null && _missing(state)) _resets(w, state),
            if (state != null && usable && state.tasks.isNotEmpty)
              SettingsItem(
                w.phoneOneModel,
                key: const ValueKey(PhoneSetting.oneModel),
                detail: w.phoneOneModelNote,
                action: SettingAction.perform,
                onTap: busy
                    ? null
                    : () => save(state, {'tasks': const <String, String>{}}),
              ),
          ],
          footer: usable ? w.phoneModelNote : null,
          after: 20,
        ),
        if (state != null && usable) PhoneGroup(_habits(w, state), after: 20),
      ],
    );
  }

  List<Widget> _habits(ReaderStrings w, ModelSettings state) => [
    SettingsSwitch(
      w.phoneKeepNotes,
      state.settings.keepNotes,
      busy ? null : (on) => save(state, {'keepNotes': on}),
      key: const ValueKey(PhoneSetting.keepNotes),
      detail: w.phoneKeepNotesNote,
    ),
    if (state.settings.keepNotes)
      SettingsSwitch(
        w.phoneAskAboutChapters,
        state.settings.askAboutChapters ?? true,
        busy ? null : (on) => save(state, {'askAboutChapters': on}),
        key: const ValueKey(PhoneSetting.askAboutChapters),
        detail: w.phoneAskAboutChaptersNote,
      ),
    if (state.settings.lookForBooks != null ||
        (widget.session.adding?.looksUp ?? false))
      SettingsSwitch(
        w.phoneLookForBooks,
        state.settings.lookForBooks ?? false,
        busy ? null : (on) => save(state, {'lookForBooks': on}),
        key: const ValueKey(PhoneSetting.lookForBooks),
        detail: w.phoneLookForBooksNote,
      ),
  ];

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final state = this.state;
    final model = state?.effective;
    final usable = model?.asDefault == true;
    final sources = state?.defaultModel == 'source';
    final selectable =
        state != null && !busy && state.models.any((m) => m.asDefault);
    if (SettingsPane.holds(context)) return _wide(context, state, selectable);
    return PhoneGroup([
      PhoneRow(
        w.phoneAiAccounts,
        key: const ValueKey(PhoneSetting.aiAccounts),
        onTap: accounts,
      ),
      if (failed)
        PhoneRow(
          w.settingsModel,
          value: w.commonTryAgain,
          disclosure: false,
          onTap: load,
        )
      else
        PhoneRow(
          w.settingsModel,
          key: const ValueKey(PhoneSetting.model),
          value: state == null
              ? null
              : sources
              ? w.optionsSourcesOnly
              : usable
              ? model!.label
              : _missing(state)
              ? model?.service ?? w.optionsUnavailable
              : w.phoneModelNone,
          subtitle: usable && state?.defaultModel == 'auto'
              ? w.phoneModelAuto
              : _missing(state)
              ? w.aiChoiceMissing
              : null,
          onTap: selectable ? () => choose(state) : null,
        ),
      if (state != null && _missing(state)) _resets(w, state),
      if (state != null && usable && state.tasks.isNotEmpty)
        SettingsItem(
          w.phoneOneModel,
          key: const ValueKey(PhoneSetting.oneModel),
          detail: w.phoneOneModelNote,
          action: SettingAction.perform,
          onTap: busy
              ? null
              : () => save(state, {'tasks': const <String, String>{}}),
        ),
      if (state != null && usable) ..._habits(w, state),
    ], footer: usable ? w.phoneModelNote : null);
  }
}
