import 'package:material_ui/material_ui.dart';

import '../../data/picker.dart'
    if (dart.library.js_interop) '../../data/web_picker.dart';
import '../../ui/readable_text.dart';
import '../i18n/language.dart';
import '../market/plugins_page.dart';
import '../settings/heading.dart';
import '../settings/phone_rows.dart';
import 'common.dart';
import 'metadata.dart';
import 'provider_review.dart';
import 'runtime.dart';
import 'speech_service.dart';
import 'voice_service.dart';

class OwnerIntelligence extends StatelessWidget {
  const OwnerIntelligence(this.api, {super.key});
  final Api api;
  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      if (displayOf(context).readerChrome)
        PhoneGroup([
          PhoneRow(
            api.powers.install
                ? context.words.marketManageAi
                : context.words.marketTitle,
            subtitle: api.powers.install
                ? context.words.marketManageAiHelp
                : null,
            leading: const PreferenceIcon('plugins', Icons.extension_outlined),
            onTap: () => openPreference<void>(
              context,
              PluginsPage(api, custom: !displayOf(context).mobile),
            ),
          ),
        ]),
      ContainerStatus(api),
      OwnerSection(api, Operation.adminSettings, (c, value, page) {
        final operator = value['codexOperator'] == true;
        void update(Json input) =>
            page.send(Operation.updateAdminSettings, body: input);
        Widget gate(
          String label,
          String key,
          bool available,
          List<String> terms,
        ) {
          final active = value[key] == true;
          final detail = !available && !active
              ? key == 'codexVoice'
                    ? context.words.clientEnableTheOperatorPlanFirst
                    : context.words.clientUnavailableOnThisServer
              : operator && key != 'claudeReaders'
              ? context.words.adminOperatorNamed(
                  value['codexOperatorName'] ?? context.words.adminOperatorYou,
                )
              : context.words.clientEachReaderSignsInSeparately;
          final change = !available && !active
              ? null
              : (bool on) async {
                  if (on &&
                      key == 'claudeReaders' &&
                      !await reviewProvider(
                        c,
                        label,
                        terms,
                        c.words.adminClaudeConfirm,
                      )) {
                    return;
                  }
                  if (c.mounted) update({key: on});
                };
          if (displayOf(c).readerChrome) {
            return PhoneGroup([
              PhoneToggle(label, active, change, subtitle: detail),
            ], footer: terms.join('\n\n'));
          }
          return panel([
            OwnerToggle(
              title: label,
              subtitle: detail,
              value: active,
              onChanged: change,
            ),
            for (final t in terms)
              Padding(
                padding: const EdgeInsets.only(top: 10),
                child: text(t, 15, color: muted),
              ),
          ]);
        }

        final open = value['readerOpenCode'] as Json?;
        final phone = displayOf(c).readerChrome;
        bool asks(String key, String offered) =>
            !phone || value[offered] == true && value[key] != true;
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (open != null) _OpenModels(open, update),
            if (asks('claudeReaders', 'claudeOffered')) ...[
              section(context.words.adminClaudeReaders),
              gate(
                context.words.adminClaudeReadersSwitch,
                'claudeReaders',
                value['claudeOffered'] == true,
                [
                  context.words.adminClaudeQuestionTerms,
                  context.words.adminClaudeQuestionCode,
                  context.words.adminClaudeQuestionPlan,
                  context.words.adminClaudeQuestionUse,
                  context.words.adminClaudeQuestionTrust,
                ],
              ),
            ],
            if (asks('codexOperator', 'codexOffered')) ...[
              section(context.words.adminCodexOperator),
              gate(
                context.words.adminCodexSwitch,
                'codexOperator',
                value['codexOffered'] == true,
                [
                  context.words.adminCodexTermPlan,
                  context.words.adminCodexTermOnlyYou,
                  context.words.adminCodexTermExplain,
                  context.words.adminCodexTermVault,
                ],
              ),
            ],
            if (!phone || operator) ...[
              section(context.words.adminVoiceAgents),
              gate(
                context.words.adminCodexVoiceSwitch,
                'codexVoice',
                operator,
                [
                  context.words.adminCodexVoiceTermPersonal,
                  context.words.adminCodexVoiceTermMicrophone,
                  context.words.adminCodexVoiceTermNoAudio,
                  context.words.adminCodexVoiceTermAllowance,
                ],
              ),
            ],
          ],
        );
      }),
      VoiceServicePanel(api),
      SpeechServicePanel(api),
      if (!displayOf(context).mobile) MetadataJobs(api),
    ],
  );
}

class _OpenModels extends StatelessWidget {
  const _OpenModels(this.open, this.update);
  final Json open;
  final void Function(Json) update;

  Future<void> change(BuildContext context) async {
    final input = await ownerForm(context, context.words.settingsFreeModel, [
      OwnerField(
        'freeModel',
        context.words.clientOpenRouterModelID,
        value: open['freeModel'] as String? ?? '',
        hint: context.words.adminFreeModelExact,
      ),
    ]);
    if (context.mounted && input != null) update({'readerOpenCode': input});
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final fixed = open['fixed'] == true;
    final model = open['freeModel'] as String?;
    void allow(bool on) => update({
      'readerOpenCode': {'on': on},
    });
    if (displayOf(context).readerChrome) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (open['on'] != true && !fixed)
            PhoneGroup([
              PhoneToggle(w.adminOpenRouterSwitch, false, allow),
            ], footer: w.adminOpenRouterNote),
          if (open['on'] == true)
            PhoneGroup(
              [
                PhoneRow(
                  w.settingsFreeModel,
                  value: model ?? w.settingsNotSet,
                  onTap: fixed ? null : () => change(context),
                ),
                if (!fixed)
                  PhoneRow(
                    w.adminFindFreeModels,
                    disclosure: false,
                    tint: Tones.of(context).accent,
                    onTap: openFreeModels,
                  ),
              ],
              footer: fixed
                  ? '${w.adminFreeTradeOff} ${w.adminOpencodeFixed}'
                  : w.adminFreeTradeOff,
            ),
        ],
      );
    }
    return panel([
      OwnerToggle(
        title: w.adminOpencodeSwitch,
        subtitle: w.adminOpenrouterReadersNote,
        value: open['on'] == true,
        onChanged: fixed ? null : allow,
      ),
      Text(w.adminFreeTradeOff),
      gap(14),
      ReadableText(w.adminFreeModelNamed(model ?? w.settingsNotSet)),
      if (fixed)
        Text(w.adminOpencodeFixed)
      else
        actions([
          TextButton(
            onPressed: () => change(context),
            child: Text(w.clientChangeFreeModel),
          ),
          TextButton(
            onPressed: openFreeModels,
            child: Text(w.adminFindFreeModels),
          ),
        ]),
    ]);
  }
}
